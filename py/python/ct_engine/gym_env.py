from __future__ import annotations

from typing import Any, Callable, Optional

import gymnasium as gym
import numpy as np
from gymnasium import spaces

from ._ct_engine import (
    BatchEnv,
    Game,
    N_ACTIONS,
    OBS_DIM,
    OBS_IDS_DIM,
    OMNISCIENT_DIM,
)


class PTCGEnv(gym.Env):
    """Standard Gymnasium wrapper around a single `ct_engine.Game`.

    Supports both:
    - Self-play mode (`opponent_policy=None`): each `step()` returns the observation from the
      current `acting_player()`'s legal perspective (with `info["acting_player"]`).
    - Single-seat mode (`opponent_policy` provided, `hero_seat=0` or `1`): automatically advances
      opponent turns using `opponent_policy(obs_dict) -> int`.
    """

    metadata = {"render_modes": []}

    def __init__(
        self,
        deck0: Optional[list[int]] = None,
        deck1: Optional[list[int]] = None,
        seed: int = 0,
        hero_seat: int = 0,
        opponent_policy: Optional[Callable[[dict[str, np.ndarray]], int]] = None,
        include_oracle: bool = False,
    ) -> None:
        super().__init__()
        self.deck0 = deck0
        self.deck1 = deck1
        self._seed_counter = seed
        self.hero_seat = hero_seat
        self.opponent_policy = opponent_policy
        self.include_oracle = include_oracle
        self.game: Optional[Game] = None

        self.action_space = spaces.Discrete(N_ACTIONS)
        obs_spaces: dict[str, spaces.Space] = {
            "obs": spaces.Box(low=-10.0, high=10.0, shape=(OBS_DIM,), dtype=np.float32),
            "card_ids": spaces.Box(
                low=-1, high=65535, shape=(OBS_IDS_DIM,), dtype=np.int32
            ),
            "action_mask": spaces.MultiBinary(N_ACTIONS),
        }
        if include_oracle:
            obs_spaces["oracle"] = spaces.Box(
                low=-10.0, high=10.0, shape=(OMNISCIENT_DIM,), dtype=np.float32
            )
        self.observation_space = spaces.Dict(obs_spaces)

    def _build_obs(self, viewer: int) -> dict[str, np.ndarray]:
        assert self.game is not None
        obs_vec, ids_vec = self.game.encode_obs(viewer)
        mask = (
            self.game.legal_mask()
            if self.game.acting_player() == viewer
            else np.zeros(N_ACTIONS, dtype=np.bool_)
        )
        out: dict[str, np.ndarray] = {
            "obs": obs_vec,
            "card_ids": ids_vec,
            "action_mask": mask,
        }
        if self.include_oracle:
            out["oracle"] = self.game.encode_omniscient(viewer)
        return out

    def _advance_opponent(self) -> None:
        assert self.game is not None
        if self.opponent_policy is None:
            return
        while not self.game.is_over():
            actor = self.game.acting_player()
            if actor is None or actor == self.hero_seat:
                break
            opp_obs = self._build_obs(actor)
            opp_act = int(self.opponent_policy(opp_obs))
            self.game.step(opp_act)

    def reset(
        self,
        *,
        seed: Optional[int] = None,
        options: Optional[dict[str, Any]] = None,
    ) -> tuple[dict[str, np.ndarray], dict[str, Any]]:
        super().reset(seed=seed)
        if seed is not None:
            self._seed_counter = int(seed)
        else:
            self._seed_counter += 1
        if options:
            if "deck0" in options:
                self.deck0 = options["deck0"]
            if "deck1" in options:
                self.deck1 = options["deck1"]

        self.game = Game(self.deck0, self.deck1, self._seed_counter)
        self._advance_opponent()
        viewer = (
            self.hero_seat
            if self.opponent_policy is not None
            else (self.game.acting_player() or 0)
        )
        return self._build_obs(viewer), {
            "acting_player": self.game.acting_player(),
            "turn": self.game.turn(),
        }

    def step(
        self, action: int
    ) -> tuple[dict[str, np.ndarray], float, bool, bool, dict[str, Any]]:
        assert self.game is not None, "Call reset() before step()"
        prev_actor = self.game.acting_player()
        self.game.step(int(action))
        self._advance_opponent()

        terminated = self.game.is_over()
        reward = 0.0
        if terminated:
            w = self.game.winner()
            ref_player = (
                self.hero_seat
                if self.opponent_policy is not None
                else (prev_actor if prev_actor is not None else 0)
            )
            if w == ref_player:
                reward = 1.0
            elif w in (0, 1):
                reward = -1.0

        viewer = (
            self.hero_seat
            if self.opponent_policy is not None
            else (self.game.acting_player() if self.game.acting_player() is not None else 0)
        )
        return (
            self._build_obs(viewer),
            reward,
            terminated,
            False,
            {
                "acting_player": self.game.acting_player(),
                "turn": self.game.turn(),
                "winner": self.game.winner(),
            },
        )


class PTCGVectorEnv:
    """Zero-copy pre-allocated NumPy wrapper around `ct_engine.BatchEnv`.

    Allocates all observation, card-ID, optional oracle, mask, reward, done, and acting-player
    buffers once at construction time, then steps `n_games` in parallel without the Python GIL.
    """

    def __init__(
        self,
        n_games: int = 512,
        threads: int = 16,
        deck0: Optional[list[int]] = None,
        deck1: Optional[list[int]] = None,
        seed: int = 0,
        auto_reset: bool = True,
        include_oracle: bool = False,
    ) -> None:
        self.n_games = n_games
        self.threads = threads
        self.include_oracle = include_oracle
        self.env = BatchEnv(
            n_games=n_games,
            threads=threads,
            deck0=deck0,
            deck1=deck1,
            seed=seed,
            auto_reset=auto_reset,
        )
        self.obs = np.zeros((n_games, OBS_DIM), dtype=np.float32)
        self.card_ids = np.full((n_games, OBS_IDS_DIM), -1, dtype=np.int32)
        self.oracle = (
            np.zeros((n_games, OMNISCIENT_DIM), dtype=np.float32)
            if include_oracle
            else None
        )
        self.action_mask = np.zeros((n_games, N_ACTIONS), dtype=np.bool_)
        self.rewards = np.zeros((n_games,), dtype=np.float32)
        self.dones = np.zeros((n_games,), dtype=np.bool_)
        self.acting_player = np.zeros((n_games,), dtype=np.int8)

    def set_decks(self, game_idx: int, deck0: list[int], deck1: list[int]) -> None:
        self.env.set_decks(game_idx, deck0, deck1)

    def set_all_decks(self, deck0: list[int], deck1: list[int]) -> None:
        self.env.set_all_decks(deck0, deck1)

    def reset(self) -> dict[str, np.ndarray]:
        self.env.reset_into(
            self.obs, self.card_ids, self.action_mask, self.acting_player
        )
        out = {
            "obs": self.obs,
            "card_ids": self.card_ids,
            "action_mask": self.action_mask,
            "acting_player": self.acting_player,
        }
        return out

    def step(
        self, actions: np.ndarray
    ) -> tuple[dict[str, np.ndarray], np.ndarray, np.ndarray, dict[str, np.ndarray]]:
        actions_i64 = np.ascontiguousarray(actions, dtype=np.int64)
        if self.include_oracle and self.oracle is not None:
            self.env.step_with_oracle_into(
                actions_i64,
                self.obs,
                self.card_ids,
                self.oracle,
                self.action_mask,
                self.rewards,
                self.dones,
                self.acting_player,
            )
            obs_dict = {
                "obs": self.obs,
                "card_ids": self.card_ids,
                "oracle": self.oracle,
                "action_mask": self.action_mask,
            }
        else:
            self.env.step_into(
                actions_i64,
                self.obs,
                self.card_ids,
                self.action_mask,
                self.rewards,
                self.dones,
                self.acting_player,
            )
            obs_dict = {
                "obs": self.obs,
                "card_ids": self.card_ids,
                "action_mask": self.action_mask,
            }
        return obs_dict, self.rewards, self.dones, {"acting_player": self.acting_player}

    def sample_legal_actions(self, seed: int, out: Optional[np.ndarray] = None) -> np.ndarray:
        if out is None:
            out = np.empty((self.n_games,), dtype=np.int64)
        self.env.sample_legal_actions_into(seed, out)
        return out
