use std::collections::HashMap;

use numpy::{
    PyArray1, PyReadonlyArray1, PyReadwriteArray1, PyReadwriteArray2, PyUntypedArrayMethods,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use rayon::prelude::*;

use ct_core::action::Action;
use ct_core::rng::Rng;
use ct_core::types::DECK_SIZE;
use ct_core::ui;
use ct_core::{
    CardDefId, GameOutcome, GameState, N_ACTIONS, OBS_DIM, OBS_IDS_DIM, OMNISCIENT_DIM,
    UI_PROTOCOL, all_attack_metadata, all_card_metadata, check_invariants, sample_fire_deck,
    sample_water_grass_deck,
};

fn vec_to_deck(v: Vec<u16>) -> PyResult<[CardDefId; DECK_SIZE]> {
    if v.len() != DECK_SIZE {
        return Err(PyValueError::new_err(format!(
            "deck must have exactly {DECK_SIZE} cards, got {}",
            v.len()
        )));
    }
    let mut arr = [0u16; DECK_SIZE];
    arr.copy_from_slice(&v);
    Ok(arr)
}

fn json_to_py(py: Python<'_>, json_str: &str) -> PyResult<Py<PyAny>> {
    let json_mod = py.import("json")?;
    let obj = json_mod.call_method1("loads", (json_str,))?;
    Ok(obj.unbind())
}

/// Decode one flat action index into a pure `ct-ui/1` structural descriptor.
///
/// This mirrors `Action::decode` exactly and never touches hidden state, so it
/// is safe to call for any action index. Returns `None` when `action_idx` is
/// outside `0..N_ACTIONS`.
#[pyfunction]
fn describe_action(py: Python<'_>, action_idx: usize) -> PyResult<Py<PyAny>> {
    match ui::describe_action(action_idx) {
        Some(desc) => {
            let s = serde_json::to_string(&desc)
                .map_err(|e| PyValueError::new_err(e.to_string()))?;
            json_to_py(py, &s)
        }
        None => Ok(py.None()),
    }
}

/// Return the pure `ct-ui/1` descriptor for every action index in `0..N_ACTIONS`.
#[pyfunction]
fn action_index_descriptors(py: Python<'_>) -> PyResult<Py<PyAny>> {
    let descs = ui::action_index_descriptors();
    let s = serde_json::to_string(&descs).map_err(|e| PyValueError::new_err(e.to_string()))?;
    json_to_py(py, &s)
}

/// Export static metadata for all registered cards (aligns with `cabt`'s `all_card_data()`).
#[pyfunction]
fn all_card_data(py: Python<'_>) -> PyResult<Py<PyAny>> {
    let meta = all_card_metadata();
    let s = serde_json::to_string(&meta).map_err(|e| PyValueError::new_err(e.to_string()))?;
    json_to_py(py, &s)
}

/// Export static metadata for all attacks across the card database (aligns with `cabt`'s `all_attack()`).
#[pyfunction]
fn all_attacks(py: Python<'_>) -> PyResult<Py<PyAny>> {
    let meta = all_attack_metadata();
    let s = serde_json::to_string(&meta).map_err(|e| PyValueError::new_err(e.to_string()))?;
    json_to_py(py, &s)
}

/// Return built-in sample & Standard meta decks as `{name: [card_def_id; 60]}`.
#[pyfunction]
fn builtin_decks() -> HashMap<String, Vec<u16>> {
    let mut m = HashMap::new();
    m.insert("fire".to_string(), sample_fire_deck().to_vec());
    m.insert("water_grass".to_string(), sample_water_grass_deck().to_vec());
    if let Ok(meta) = ct_sets::all_meta_decks() {
        for (name, deck) in meta {
            m.insert(name.to_string(), deck.to_vec());
        }
    }
    m
}

/// Parse a PTCGL-format decklist text into a 60-card `CardDefId` list.
#[pyfunction]
fn parse_ptcgl_decklist(text: &str) -> PyResult<Vec<u16>> {
    ct_sets::parse_ptcgl_decklist(text)
        .map(|d| d.to_vec())
        .map_err(|e| PyValueError::new_err(e))
}

/// Canonical rule hash (hex) for the registered Standard DB + script revision.
#[pyfunction]
fn rule_hash() -> String {
    ct_sets::rule_hash_hex()
}

/// Limitless meta coverage + unimplemented-card queue as JSON.
#[pyfunction]
fn meta_report() -> String {
    ct_sets::meta_report_json()
}

/// List benchmark cases in a directory as JSON.
#[pyfunction]
fn bench_cases(dir: &str) -> PyResult<String> {
    let cases = ct_sets::bench::load_cases(std::path::Path::new(dir))
        .map_err(PyValueError::new_err)?;
    let out: Vec<_> = cases
        .iter()
        .map(|c| {
            serde_json::json!({
                "id": c.id,
                "name": c.name,
                "description": c.description,
                "hero_seat": c.hero_seat,
                "objective": c.objective,
                "max_steps": c.max_steps,
                "reference_actions": c.reference_actions,
            })
        })
        .collect();
    serde_json::to_string(&out).map_err(|e| PyValueError::new_err(e.to_string()))
}

/// Score an external action sequence against a CT-Bench case JSON.
#[pyfunction]
fn bench_score(case_json: &str, actions: Vec<u16>) -> PyResult<String> {
    let case = ct_sets::bench::BenchCase::from_json(case_json)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    let score = case
        .evaluate(&actions)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    serde_json::to_string(&score).map_err(|e| PyValueError::new_err(e.to_string()))
}

/// Verify a CT-Bench action sequence and return its canonical replay JSON.
#[pyfunction]
fn bench_replay(case_json: &str, actions: Vec<u16>) -> PyResult<String> {
    let case = ct_sets::bench::BenchCase::from_json(case_json)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    let replay = case
        .to_verified_replay(&actions)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    replay
        .to_json_pretty()
        .map_err(|e| PyValueError::new_err(e.to_string()))
}

/// Single-match interactive & search-capable game handle (aligns with `cabt` + M3 extensions).
#[pyclass]
#[derive(Clone)]
pub struct Game {
    state: GameState,
}

#[pymethods]
impl Game {
    #[new]
    #[pyo3(signature = (deck0=None, deck1=None, seed=0))]
    fn new(deck0: Option<Vec<u16>>, deck1: Option<Vec<u16>>, seed: u64) -> PyResult<Self> {
        let d0 = match deck0 {
            Some(v) => vec_to_deck(v)?,
            None => sample_fire_deck(),
        };
        let d1 = match deck1 {
            Some(v) => vec_to_deck(v)?,
            None => sample_water_grass_deck(),
        };
        Ok(Self {
            state: GameState::new(d0, d1, seed),
        })
    }

    fn step(&mut self, action_idx: usize) -> PyResult<()> {
        self.state
            .step_index(action_idx)
            .map_err(|e| PyValueError::new_err(e))
    }

    fn legal_actions(&self) -> Vec<usize> {
        if self.state.is_over() {
            return Vec::new();
        }
        let mask = self.state.legal_mask();
        mask.iter()
            .enumerate()
            .filter_map(|(i, &ok)| if ok { Some(i) } else { None })
            .collect()
    }

    fn legal_mask<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<bool>> {
        let mask = self.state.legal_mask();
        PyArray1::from_slice(py, &mask)
    }

    fn acting_player(&self) -> Option<u8> {
        self.state.acting_player()
    }

    fn is_over(&self) -> bool {
        self.state.is_over()
    }

    fn turn(&self) -> u16 {
        self.state.turn
    }

    /// Returns None if ongoing, 0 for P0, 1 for P1, 2 for Draw, 3 for SuddenDeathNeeded.
    fn winner(&self) -> Option<i8> {
        self.state.winner.map(|w| match w {
            GameOutcome::Winner(p) => p as i8,
            GameOutcome::Draw => 2,
            GameOutcome::SuddenDeathNeeded => 3,
        })
    }

    /// Strictly fog-of-war isolated structured observation dictionary for `viewer`.
    fn observe_view(&self, py: Python<'_>, viewer: u8) -> PyResult<Py<PyAny>> {
        if viewer > 1 {
            return Err(PyValueError::new_err("viewer must be 0 or 1"));
        }
        let v = self.state.observe_view(viewer);
        let s = serde_json::to_string(&v).map_err(|e| PyValueError::new_err(e.to_string()))?;
        json_to_py(py, &s)
    }

    /// Full ground-truth omniscient observation dictionary for Oracle Critics / Belief Networks.
    fn omniscient_view(&self, py: Python<'_>, perspective: u8) -> PyResult<Py<PyAny>> {
        if perspective > 1 {
            return Err(PyValueError::new_err("perspective must be 0 or 1"));
        }
        let v = self.state.omniscient_view(perspective);
        let s = serde_json::to_string(&v).map_err(|e| PyValueError::new_err(e.to_string()))?;
        json_to_py(py, &s)
    }

    /// Encode strictly fog-of-war isolated flat `(obs_f32, card_ids_i32)` NumPy arrays.
    fn encode_obs<'py>(
        &self,
        py: Python<'py>,
        viewer: u8,
    ) -> PyResult<(Bound<'py, PyArray1<f32>>, Bound<'py, PyArray1<i32>>)> {
        if viewer > 1 {
            return Err(PyValueError::new_err("viewer must be 0 or 1"));
        }
        let mut obs = vec![0.0f32; OBS_DIM];
        let mut ids = vec![-1i32; OBS_IDS_DIM];
        self.state.encode_obs(viewer, &mut obs);
        self.state.encode_obs_ids(viewer, &mut ids);
        Ok((PyArray1::from_vec(py, obs), PyArray1::from_vec(py, ids)))
    }

    /// Encode omniscient flat `f32` NumPy array for Oracle Critic.
    fn encode_omniscient<'py>(
        &self,
        py: Python<'py>,
        perspective: u8,
    ) -> PyResult<Bound<'py, PyArray1<f32>>> {
        if perspective > 1 {
            return Err(PyValueError::new_err("perspective must be 0 or 1"));
        }
        let mut out = vec![0.0f32; OMNISCIENT_DIM];
        self.state.encode_omniscient(perspective, &mut out);
        Ok(PyArray1::from_vec(py, out))
    }

    /// Return recent events (filtered to `viewer`'s legal visibility if `viewer` is given, else all).
    #[pyo3(signature = (viewer=None))]
    fn event_log(&self, py: Python<'_>, viewer: Option<u8>) -> PyResult<Py<PyAny>> {
        let evs = match viewer {
            Some(v) if v <= 1 => self.state.event_log.visible_events(v),
            Some(_) => return Err(PyValueError::new_err("viewer must be 0 or 1")),
            None => self.state.event_log.all_events(),
        };
        let s = serde_json::to_string(&evs).map_err(|e| PyValueError::new_err(e.to_string()))?;
        json_to_py(py, &s)
    }

    /// Return legal events with `seq >= from_seq`, legally visible to `viewer`.
    ///
    /// Use `ui_snapshot(viewer)["next_event_seq"]` as the initial cursor. If the
    /// cursor is older than `oldest_event_seq`, reload a full snapshot instead.
    #[pyo3(signature = (viewer, from_seq))]
    fn event_log_from(
        &self,
        py: Python<'_>,
        viewer: u8,
        from_seq: u32,
    ) -> PyResult<Py<PyAny>> {
        if viewer > 1 {
            return Err(PyValueError::new_err("viewer must be 0 or 1"));
        }
        let evs = self.state.event_log.visible_events_from(viewer, from_seq);
        let s = serde_json::to_string(&evs).map_err(|e| PyValueError::new_err(e.to_string()))?;
        json_to_py(py, &s)
    }

    /// One `ct-ui/1` descriptor per legal action for `viewer` (empty if not acting).
    fn action_descriptors(&self, py: Python<'_>, viewer: u8) -> PyResult<Py<PyAny>> {
        if viewer > 1 {
            return Err(PyValueError::new_err("viewer must be 0 or 1"));
        }
        let actions = self.state.action_descriptors(viewer);
        let s = serde_json::to_string(&actions).map_err(|e| PyValueError::new_err(e.to_string()))?;
        json_to_py(py, &s)
    }

    /// Describe one legal action for `viewer` (`None` if not acting / not legal).
    fn describe_action(
        &self,
        py: Python<'_>,
        viewer: u8,
        action_idx: usize,
    ) -> PyResult<Py<PyAny>> {
        if viewer > 1 {
            return Err(PyValueError::new_err("viewer must be 0 or 1"));
        }
        match self.state.describe_action(viewer, action_idx) {
            Some(desc) => {
                let s = serde_json::to_string(&desc)
                    .map_err(|e| PyValueError::new_err(e.to_string()))?;
                json_to_py(py, &s)
            }
            None => Ok(py.None()),
        }
    }

    /// Complete `ct-ui/1` snapshot for `viewer`.
    fn ui_snapshot(&self, py: Python<'_>, viewer: u8) -> PyResult<Py<PyAny>> {
        if viewer > 1 {
            return Err(PyValueError::new_err("viewer must be 0 or 1"));
        }
        let snapshot = self.state.ui_snapshot(viewer);
        let s = serde_json::to_string(&snapshot)
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        json_to_py(py, &s)
    }

    fn clone(&self) -> Self {
        Clone::clone(self)
    }

    fn reseed(&mut self, seed: u64) {
        self.state.reseed(seed);
    }

    /// Legal hidden-information resampling from `viewer`'s perspective with a fresh RNG seed.
    #[pyo3(signature = (viewer, new_seed, opp_prior=None))]
    fn determinize(
        &self,
        viewer: u8,
        new_seed: u64,
        opp_prior: Option<Vec<(u16, f32)>>,
    ) -> PyResult<Self> {
        if viewer > 1 {
            return Err(PyValueError::new_err("viewer must be 0 or 1"));
        }
        let det = self
            .state
            .determinize(viewer, opp_prior.as_deref(), new_seed);
        Ok(Self { state: det })
    }

    /// Alias for `determinize` aligning with `cabt`'s `search_begin` tree-search workflow.
    #[pyo3(signature = (viewer, new_seed, opp_prior=None))]
    fn search_begin(
        &self,
        viewer: u8,
        new_seed: u64,
        opp_prior: Option<Vec<(u16, f32)>>,
    ) -> PyResult<Self> {
        self.determinize(viewer, new_seed, opp_prior)
    }

    /// Batch single-step lookahead over all legal actions.
    #[pyo3(signature = (probe_seed=0))]
    fn probe_actions(&self, py: Python<'_>, probe_seed: u64) -> PyResult<Py<PyAny>> {
        let probes = self.state.probe_actions(probe_seed);
        let s = serde_json::to_string(&probes).map_err(|e| PyValueError::new_err(e.to_string()))?;
        json_to_py(py, &s)
    }

    /// Export a `ct-scenario/1` endgame snapshot (rule-hash locked).
    #[pyo3(signature = (name="snapshot", description=""))]
    fn to_snapshot_json(&self, name: &str, description: &str) -> PyResult<String> {
        ct_sets::replay::Scenario::from_state(self.state.clone(), name, description)
            .to_json()
            .map_err(|e| PyValueError::new_err(e.to_string()))
    }

    /// Load a `ct-scenario/1` snapshot, rejecting a rule-hash mismatch.
    #[staticmethod]
    fn from_snapshot_json(s: &str) -> PyResult<Self> {
        let scenario = ct_sets::replay::Scenario::from_json(s)
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        scenario
            .check_hash()
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        Ok(Self {
            state: scenario.state,
        })
    }

    fn state_digest(&self) -> String {
        ct_sets::replay::state_digest(&self.state)
    }

    fn to_json(&self) -> PyResult<String> {
        self.state
            .to_json()
            .map_err(|e| PyValueError::new_err(e.to_string()))
    }

    #[staticmethod]
    fn from_json(s: &str) -> PyResult<Self> {
        GameState::from_json(s)
            .map(|state| Self { state })
            .map_err(|e| PyValueError::new_err(e.to_string()))
    }

    fn check_invariants(&self) -> PyResult<()> {
        check_invariants(&self.state).map_err(PyValueError::new_err)
    }
}

/// Deterministic replay session: record actions, verify, serialize.
#[pyclass(name = "Replay")]
pub struct PyReplay {
    inner: ct_sets::replay::Replay,
    state: GameState,
}

#[pymethods]
impl PyReplay {
    #[new]
    #[pyo3(signature = (deck0, deck1, seed=0))]
    fn new(deck0: Vec<u16>, deck1: Vec<u16>, seed: u64) -> PyResult<Self> {
        let d0 = vec_to_deck(deck0)?;
        let d1 = vec_to_deck(deck1)?;
        let inner = ct_sets::replay::Replay::start(d0, d1, seed);
        let state = inner.initial_state.clone();
        Ok(Self { inner, state })
    }

    fn step(&mut self, action_idx: usize) -> PyResult<()> {
        let action = Action::decode(action_idx)
            .ok_or_else(|| PyValueError::new_err("action index out of range"))?;
        if self.state.is_over() {
            return Err(PyValueError::new_err("game is already over"));
        }
        if !self.state.legal_mask()[action.encode()] {
            return Err(PyValueError::new_err("illegal action"));
        }
        let before = self.state.clone();
        self.state
            .step(action)
            .map_err(|e| PyValueError::new_err(e))?;
        self.inner.record(&before, &self.state, action);
        Ok(())
    }

    fn verify(&self) -> PyResult<String> {
        let v = self
            .inner
            .verify()
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        serde_json::to_string(&v.result).map_err(|e| PyValueError::new_err(e.to_string()))
    }

    fn to_json(&self) -> PyResult<String> {
        self.inner
            .to_json()
            .map_err(|e| PyValueError::new_err(e.to_string()))
    }

    #[staticmethod]
    fn from_json(s: &str) -> PyResult<Self> {
        let inner = ct_sets::replay::Replay::from_json(s)
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        let verified = inner
            .verify()
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        Ok(Self {
            state: verified.final_state,
            inner,
        })
    }

    fn steps(&self) -> usize {
        self.inner.steps.len()
    }

    fn turns(&self) -> u16 {
        self.state.turn
    }

    fn is_over(&self) -> bool {
        self.state.is_over()
    }
}

/// High-throughput GIL-free multi-threaded vectorized environment writing zero-copy into NumPy buffers.
#[pyclass]
pub struct BatchEnv {
    n_games: usize,
    threads: usize,
    auto_reset: bool,
    games: Vec<GameState>,
    decks: Vec<([CardDefId; DECK_SIZE], [CardDefId; DECK_SIZE])>,
    seeds: Vec<u64>,
    pool: rayon::ThreadPool,
}

#[pymethods]
impl BatchEnv {
    #[new]
    #[pyo3(signature = (n_games=512, threads=16, deck0=None, deck1=None, seed=0, auto_reset=true))]
    fn new(
        n_games: usize,
        threads: usize,
        deck0: Option<Vec<u16>>,
        deck1: Option<Vec<u16>>,
        seed: u64,
        auto_reset: bool,
    ) -> PyResult<Self> {
        if n_games == 0 {
            return Err(PyValueError::new_err("n_games must be >= 1"));
        }
        let threads = threads.max(1);
        let d0 = match deck0 {
            Some(v) => vec_to_deck(v)?,
            None => sample_fire_deck(),
        };
        let d1 = match deck1 {
            Some(v) => vec_to_deck(v)?,
            None => sample_water_grass_deck(),
        };

        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .map_err(|e| PyValueError::new_err(e.to_string()))?;

        let decks = vec![(d0, d1); n_games];
        let mut seeds = Vec::with_capacity(n_games);
        for i in 0..n_games {
            seeds.push(seed.wrapping_add((i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)));
        }

        let games: Vec<GameState> = pool.install(|| {
            (0..n_games)
                .into_par_iter()
                .map(|i| GameState::new(decks[i].0, decks[i].1, seeds[i]))
                .collect()
        });

        Ok(Self {
            n_games,
            threads,
            auto_reset,
            games,
            decks,
            seeds,
            pool,
        })
    }

    #[getter]
    fn n_games(&self) -> usize {
        self.n_games
    }

    #[getter]
    fn threads(&self) -> usize {
        self.threads
    }

    /// Hot-inject new decklists for a single table (takes effect on next reset of that table).
    fn set_decks(&mut self, game_idx: usize, deck0: Vec<u16>, deck1: Vec<u16>) -> PyResult<()> {
        if game_idx >= self.n_games {
            return Err(PyValueError::new_err("game_idx out of range"));
        }
        self.decks[game_idx] = (vec_to_deck(deck0)?, vec_to_deck(deck1)?);
        Ok(())
    }

    /// Hot-inject new decklists for all tables (takes effect on next reset).
    fn set_all_decks(&mut self, deck0: Vec<u16>, deck1: Vec<u16>) -> PyResult<()> {
        let pair = (vec_to_deck(deck0)?, vec_to_deck(deck1)?);
        for slot in &mut self.decks {
            *slot = pair;
        }
        Ok(())
    }

    /// Reset all tables in parallel (GIL released) and write initial observations/masks zero-copy.
    fn reset_into(
        &mut self,
        py: Python<'_>,
        mut obs_buf: PyReadwriteArray2<'_, f32>,
        mut obs_ids_buf: PyReadwriteArray2<'_, i32>,
        mut mask_buf: PyReadwriteArray2<'_, bool>,
        mut acting_buf: PyReadwriteArray1<'_, i8>,
    ) -> PyResult<()> {
        let n = self.n_games;
        if obs_buf.shape() != [n, OBS_DIM]
            || obs_ids_buf.shape() != [n, OBS_IDS_DIM]
            || mask_buf.shape() != [n, N_ACTIONS]
            || acting_buf.shape() != [n]
        {
            return Err(PyValueError::new_err("buffer shape mismatch"));
        }
        let obs_slice = obs_buf
            .as_slice_mut()
            .map_err(|_| PyValueError::new_err("obs_buf must be C-contiguous"))?;
        let ids_slice = obs_ids_buf
            .as_slice_mut()
            .map_err(|_| PyValueError::new_err("obs_ids_buf must be C-contiguous"))?;
        let mask_slice = mask_buf
            .as_slice_mut()
            .map_err(|_| PyValueError::new_err("mask_buf must be C-contiguous"))?;
        let acting_slice = acting_buf
            .as_slice_mut()
            .map_err(|_| PyValueError::new_err("acting_buf must be C-contiguous"))?;

        let games = &mut self.games;
        let decks = &self.decks;
        let seeds = &mut self.seeds;
        let pool = &self.pool;

        py.allow_threads(|| {
            pool.install(|| {
                games
                    .par_iter_mut()
                    .zip(decks.par_iter())
                    .zip(seeds.par_iter_mut())
                    .zip(obs_slice.par_chunks_exact_mut(OBS_DIM))
                    .zip(ids_slice.par_chunks_exact_mut(OBS_IDS_DIM))
                    .zip(mask_slice.par_chunks_exact_mut(N_ACTIONS))
                    .zip(acting_slice.par_iter_mut())
                    .for_each(|((((((game, deck_pair), seed), obs), ids), mask), acting)| {
                        *seed = seed.wrapping_add(1);
                        *game = GameState::new(deck_pair.0, deck_pair.1, *seed);
                        let p = game.acting_player().unwrap_or(0);
                        *acting = p as i8;
                        game.encode_obs(p, obs);
                        game.encode_obs_ids(p, ids);
                        let m = game.legal_mask();
                        mask.copy_from_slice(&m);
                    });
            });
        });
        Ok(())
    }

    /// Step all `n_games` in parallel with GIL released and zero-copy writes into NumPy buffers.
    /// `rewards_buf` receives `+1.0` if the acting player won on this step, `-1.0` if they lost, `0.0` otherwise.
    #[allow(clippy::too_many_arguments)]
    fn step_into(
        &mut self,
        py: Python<'_>,
        actions: PyReadonlyArray1<'_, i64>,
        mut obs_buf: PyReadwriteArray2<'_, f32>,
        mut obs_ids_buf: PyReadwriteArray2<'_, i32>,
        mut mask_buf: PyReadwriteArray2<'_, bool>,
        mut rewards_buf: PyReadwriteArray1<'_, f32>,
        mut dones_buf: PyReadwriteArray1<'_, bool>,
        mut acting_buf: PyReadwriteArray1<'_, i8>,
    ) -> PyResult<()> {
        let n = self.n_games;
        if actions.shape() != [n]
            || obs_buf.shape() != [n, OBS_DIM]
            || obs_ids_buf.shape() != [n, OBS_IDS_DIM]
            || mask_buf.shape() != [n, N_ACTIONS]
            || rewards_buf.shape() != [n]
            || dones_buf.shape() != [n]
            || acting_buf.shape() != [n]
        {
            return Err(PyValueError::new_err("buffer shape mismatch"));
        }
        let act_slice = actions
            .as_slice()
            .map_err(|_| PyValueError::new_err("actions must be C-contiguous"))?;
        let obs_slice = obs_buf
            .as_slice_mut()
            .map_err(|_| PyValueError::new_err("obs_buf must be C-contiguous"))?;
        let ids_slice = obs_ids_buf
            .as_slice_mut()
            .map_err(|_| PyValueError::new_err("obs_ids_buf must be C-contiguous"))?;
        let mask_slice = mask_buf
            .as_slice_mut()
            .map_err(|_| PyValueError::new_err("mask_buf must be C-contiguous"))?;
        let rew_slice = rewards_buf
            .as_slice_mut()
            .map_err(|_| PyValueError::new_err("rewards_buf must be C-contiguous"))?;
        let done_slice = dones_buf
            .as_slice_mut()
            .map_err(|_| PyValueError::new_err("dones_buf must be C-contiguous"))?;
        let acting_slice = acting_buf
            .as_slice_mut()
            .map_err(|_| PyValueError::new_err("acting_buf must be C-contiguous"))?;

        let games = &mut self.games;
        let decks = &self.decks;
        let seeds = &mut self.seeds;
        let auto_reset = self.auto_reset;
        let pool = &self.pool;

        py.allow_threads(|| {
            pool.install(|| {
                games
                    .par_iter_mut()
                    .zip(decks.par_iter())
                    .zip(seeds.par_iter_mut())
                    .zip(act_slice.par_iter())
                    .zip(obs_slice.par_chunks_exact_mut(OBS_DIM))
                    .zip(ids_slice.par_chunks_exact_mut(OBS_IDS_DIM))
                    .zip(mask_slice.par_chunks_exact_mut(N_ACTIONS))
                    .zip(rew_slice.par_iter_mut())
                    .zip(done_slice.par_iter_mut())
                    .zip(acting_slice.par_iter_mut())
                    .for_each(
                        |(
                            ((((((((game, deck_pair), seed), &act_i64), obs), ids), mask), rew),
                            done),
                            acting,
                        )| {
                            let prev_actor = game.acting_player().unwrap_or(0);
                            if !game.is_over() && act_i64 >= 0 {
                                let _ = game.step_index(act_i64 as usize);
                            }
                            if game.is_over() {
                                *done = true;
                                *rew = match game.winner {
                                    Some(GameOutcome::Winner(w)) if w == prev_actor => 1.0,
                                    Some(GameOutcome::Winner(_)) => -1.0,
                                    _ => 0.0,
                                };
                                if auto_reset {
                                    *seed = seed.wrapping_add(1);
                                    *game = GameState::new(deck_pair.0, deck_pair.1, *seed);
                                }
                            } else {
                                *done = false;
                                *rew = 0.0;
                            }

                            if let Some(p) = game.acting_player() {
                                *acting = p as i8;
                                game.encode_obs(p, obs);
                                game.encode_obs_ids(p, ids);
                                let m = game.legal_mask();
                                mask.copy_from_slice(&m);
                            } else {
                                *acting = -1;
                                mask.fill(false);
                            }
                        },
                    );
            });
        });
        Ok(())
    }

    /// Same as `step_into`, plus fills `oracle_buf` (`[n_games, OMNISCIENT_DIM]`) for Asymmetric Actor-Critic.
    #[allow(clippy::too_many_arguments)]
    fn step_with_oracle_into(
        &mut self,
        py: Python<'_>,
        actions: PyReadonlyArray1<'_, i64>,
        mut obs_buf: PyReadwriteArray2<'_, f32>,
        mut obs_ids_buf: PyReadwriteArray2<'_, i32>,
        mut oracle_buf: PyReadwriteArray2<'_, f32>,
        mut mask_buf: PyReadwriteArray2<'_, bool>,
        mut rewards_buf: PyReadwriteArray1<'_, f32>,
        mut dones_buf: PyReadwriteArray1<'_, bool>,
        mut acting_buf: PyReadwriteArray1<'_, i8>,
    ) -> PyResult<()> {
        let n = self.n_games;
        if actions.shape() != [n]
            || obs_buf.shape() != [n, OBS_DIM]
            || obs_ids_buf.shape() != [n, OBS_IDS_DIM]
            || oracle_buf.shape() != [n, OMNISCIENT_DIM]
            || mask_buf.shape() != [n, N_ACTIONS]
            || rewards_buf.shape() != [n]
            || dones_buf.shape() != [n]
            || acting_buf.shape() != [n]
        {
            return Err(PyValueError::new_err("buffer shape mismatch"));
        }
        let act_slice = actions
            .as_slice()
            .map_err(|_| PyValueError::new_err("actions must be C-contiguous"))?;
        let obs_slice = obs_buf
            .as_slice_mut()
            .map_err(|_| PyValueError::new_err("obs_buf must be C-contiguous"))?;
        let ids_slice = obs_ids_buf
            .as_slice_mut()
            .map_err(|_| PyValueError::new_err("obs_ids_buf must be C-contiguous"))?;
        let oracle_slice = oracle_buf
            .as_slice_mut()
            .map_err(|_| PyValueError::new_err("oracle_buf must be C-contiguous"))?;
        let mask_slice = mask_buf
            .as_slice_mut()
            .map_err(|_| PyValueError::new_err("mask_buf must be C-contiguous"))?;
        let rew_slice = rewards_buf
            .as_slice_mut()
            .map_err(|_| PyValueError::new_err("rewards_buf must be C-contiguous"))?;
        let done_slice = dones_buf
            .as_slice_mut()
            .map_err(|_| PyValueError::new_err("dones_buf must be C-contiguous"))?;
        let acting_slice = acting_buf
            .as_slice_mut()
            .map_err(|_| PyValueError::new_err("acting_buf must be C-contiguous"))?;

        let games = &mut self.games;
        let decks = &self.decks;
        let seeds = &mut self.seeds;
        let auto_reset = self.auto_reset;
        let pool = &self.pool;

        py.allow_threads(|| {
            pool.install(|| {
                games
                    .par_iter_mut()
                    .zip(decks.par_iter())
                    .zip(seeds.par_iter_mut())
                    .zip(act_slice.par_iter())
                    .zip(obs_slice.par_chunks_exact_mut(OBS_DIM))
                    .zip(ids_slice.par_chunks_exact_mut(OBS_IDS_DIM))
                    .zip(oracle_slice.par_chunks_exact_mut(OMNISCIENT_DIM))
                    .zip(mask_slice.par_chunks_exact_mut(N_ACTIONS))
                    .zip(rew_slice.par_iter_mut())
                    .zip(done_slice.par_iter_mut())
                    .zip(acting_slice.par_iter_mut())
                    .for_each(
                        |(
                            (
                                (
                                    (
                                        ((((((game, deck_pair), seed), &act_i64), obs), ids), oracle),
                                        mask,
                                    ),
                                    rew,
                                ),
                                done,
                            ),
                            acting,
                        )| {
                            let prev_actor = game.acting_player().unwrap_or(0);
                            if !game.is_over() && act_i64 >= 0 {
                                let _ = game.step_index(act_i64 as usize);
                            }
                            if game.is_over() {
                                *done = true;
                                *rew = match game.winner {
                                    Some(GameOutcome::Winner(w)) if w == prev_actor => 1.0,
                                    Some(GameOutcome::Winner(_)) => -1.0,
                                    _ => 0.0,
                                };
                                if auto_reset {
                                    *seed = seed.wrapping_add(1);
                                    *game = GameState::new(deck_pair.0, deck_pair.1, *seed);
                                }
                            } else {
                                *done = false;
                                *rew = 0.0;
                            }

                            if let Some(p) = game.acting_player() {
                                *acting = p as i8;
                                game.encode_obs(p, obs);
                                game.encode_obs_ids(p, ids);
                                game.encode_omniscient(p, oracle);
                                let m = game.legal_mask();
                                mask.copy_from_slice(&m);
                            } else {
                                *acting = -1;
                                mask.fill(false);
                            }
                        },
                    );
            });
        });
        Ok(())
    }

    /// Sample one uniformly random legal action per table in parallel into `out_actions` (zero-copy).
    fn sample_legal_actions_into(
        &self,
        py: Python<'_>,
        seed: u64,
        mut out_actions: PyReadwriteArray1<'_, i64>,
    ) -> PyResult<()> {
        if out_actions.shape() != [self.n_games] {
            return Err(PyValueError::new_err("out_actions shape mismatch"));
        }
        let out_slice = out_actions
            .as_slice_mut()
            .map_err(|_| PyValueError::new_err("out_actions must be C-contiguous"))?;
        let games = &self.games;
        let pool = &self.pool;

        py.allow_threads(|| {
            pool.install(|| {
                games
                    .par_iter()
                    .enumerate()
                    .zip(out_slice.par_iter_mut())
                    .for_each(|((i, game), dst)| {
                        if game.is_over() {
                            *dst = -1;
                            return;
                        }
                        let mask = game.legal_mask();
                        let mut legal = [0usize; N_ACTIONS];
                        let mut count = 0usize;
                        for (idx, &ok) in mask.iter().enumerate() {
                            if ok {
                                legal[count] = idx;
                                count += 1;
                            }
                        }
                        if count == 0 {
                            *dst = -1;
                        } else {
                            let mut rng = Rng::from_seed(
                                seed.wrapping_add((i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)),
                            );
                            *dst = legal[rng.gen_range(count)] as i64;
                        }
                    });
            });
        });
        Ok(())
    }
}

#[pymodule]
fn _ct_engine(m: &Bound<'_, PyModule>) -> PyResult<()> {
    // Automatically register Standard card database & script hooks on import.
    ct_sets::init_standard();

    m.add("N_ACTIONS", N_ACTIONS)?;
    m.add("OBS_DIM", OBS_DIM)?;
    m.add("OBS_IDS_DIM", OBS_IDS_DIM)?;
    m.add("OMNISCIENT_DIM", OMNISCIENT_DIM)?;
    m.add("DECK_SIZE", DECK_SIZE)?;
    m.add("UI_PROTOCOL", UI_PROTOCOL)?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;

    m.add_function(wrap_pyfunction!(describe_action, m)?)?;
    m.add_function(wrap_pyfunction!(action_index_descriptors, m)?)?;
    m.add_function(wrap_pyfunction!(all_card_data, m)?)?;
    m.add_function(wrap_pyfunction!(all_attacks, m)?)?;
    m.add_function(wrap_pyfunction!(builtin_decks, m)?)?;
    m.add_function(wrap_pyfunction!(parse_ptcgl_decklist, m)?)?;
    m.add_function(wrap_pyfunction!(rule_hash, m)?)?;
    m.add_function(wrap_pyfunction!(meta_report, m)?)?;
    m.add_function(wrap_pyfunction!(bench_cases, m)?)?;
    m.add_function(wrap_pyfunction!(bench_score, m)?)?;
    m.add_function(wrap_pyfunction!(bench_replay, m)?)?;

    m.add_class::<Game>()?;
    m.add_class::<PyReplay>()?;
    m.add_class::<BatchEnv>()?;
    Ok(())
}
