use std::ffi::{c_char, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::AtomicBool;
use std::sync::OnceLock;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use libloading::Library;

use super::moteur::{arrete, Morceau};

pub const BIBLIOTHEQUES: [&str; 4] = ["libggml-base.so", "libggml.so", "libllama.so", "libmtmd.so"];

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ParamsModele {
    devices: *mut c_void,
    tensor_buft_overrides: *const c_void,
    n_gpu_layers: i32,
    split_mode: i32,
    load_mode: i32,
    lazy_mode: i32,
    main_gpu: i32,
    tensor_split: *const f32,
    progress_callback: *const c_void,
    progress_callback_user_data: *mut c_void,
    kv_overrides: *const c_void,
    vocab_only: bool,
    check_tensors: bool,
    use_extra_bufts: bool,
    no_host: bool,
    no_alloc: bool,
    load_mtp: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ParamsContexte {
    n_ctx: u32,
    n_batch: u32,
    n_ubatch: u32,
    n_seq_max: u32,
    n_rs_seq: u32,
    n_outputs_max: u32,
    n_outputs_max_per_seq: u32,
    n_threads: i32,
    n_threads_batch: i32,
    ctx_type: i32,
    rope_scaling_type: i32,
    pooling_type: i32,
    attention_type: i32,
    flash_attn_type: i32,
    rope_freq_base: f32,
    rope_freq_scale: f32,
    yarn_ext_factor: f32,
    yarn_attn_factor: f32,
    yarn_beta_fast: f32,
    yarn_beta_slow: f32,
    yarn_orig_ctx: u32,
    cb_eval: *const c_void,
    cb_eval_user_data: *mut c_void,
    type_k: i32,
    type_v: i32,
    moe_cache_size: usize,
    moe_cache_cpu_share: f32,
    abort_callback: *const c_void,
    abort_callback_data: *mut c_void,
    embeddings: bool,
    offload_kqv: bool,
    no_perf: bool,
    op_offload: bool,
    swa_full: bool,
    kv_unified: bool,
    samplers: *mut c_void,
    n_samplers: usize,
    ctx_other: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ParamsMtmd {
    use_gpu: bool,
    device: *mut c_void,
    print_timings: bool,
    n_threads: i32,
    image_marker: *const c_char,
    media_marker: *const c_char,
    flash_attn_type: i32,
    warmup: bool,
    image_min_tokens: i32,
    image_max_tokens: i32,
    cb_eval: *const c_void,
    cb_eval_user_data: *mut c_void,
    batch_max_tokens: i32,
    progress_callback: *const c_void,
    progress_callback_user_data: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Lot {
    n_tokens: i32,
    token: *mut i32,
    embd: *mut f32,
    pos: *mut i32,
    n_seq_id: *mut i32,
    seq_id: *mut *mut i32,
    logits: *mut i8,
}

#[repr(C)]
struct MessageC {
    role: *const c_char,
    content: *const c_char,
}

#[repr(C)]
struct TexteMtmd {
    text: *const c_char,
    text_len: usize,
    add_special: bool,
    parse_special: bool,
}

#[repr(C)]
struct ParamsChaine {
    no_perf: bool,
}

type P = *mut c_void;

struct Api {
    backend_init: unsafe extern "C" fn(),
    load_all_from_path: unsafe extern "C" fn(*const c_char),
    model_default_params: unsafe extern "C" fn() -> ParamsModele,
    context_default_params: unsafe extern "C" fn() -> ParamsContexte,
    model_load_from_file: unsafe extern "C" fn(*const c_char, ParamsModele) -> P,
    model_free: unsafe extern "C" fn(P),
    init_from_model: unsafe extern "C" fn(P, ParamsContexte) -> P,
    free: unsafe extern "C" fn(P),
    model_get_vocab: unsafe extern "C" fn(P) -> P,
    model_chat_template: unsafe extern "C" fn(P, *const c_char) -> *const c_char,
    chat_apply_template: unsafe extern "C" fn(*const c_char, *const MessageC, usize, bool, *mut c_char, i32) -> i32,
    tokenize: unsafe extern "C" fn(P, *const c_char, i32, *mut i32, i32, bool, bool) -> i32,
    token_to_piece: unsafe extern "C" fn(P, i32, *mut c_char, i32, i32, bool) -> i32,
    batch_get_one: unsafe extern "C" fn(*mut i32, i32) -> Lot,
    decode: unsafe extern "C" fn(P, Lot) -> i32,
    get_memory: unsafe extern "C" fn(P) -> P,
    memory_clear: unsafe extern "C" fn(P, bool),
    memory_seq_rm: unsafe extern "C" fn(P, i32, i32, i32) -> bool,
    state_seq_get_size: unsafe extern "C" fn(P, i32) -> usize,
    state_seq_get_data: unsafe extern "C" fn(P, *mut u8, usize, i32) -> usize,
    state_seq_set_data: unsafe extern "C" fn(P, *const u8, usize, i32) -> usize,
    vocab_is_eog: unsafe extern "C" fn(P, i32) -> bool,
    n_ctx: unsafe extern "C" fn(P) -> u32,
    n_batch: unsafe extern "C" fn(P) -> u32,
    chain_default_params: unsafe extern "C" fn() -> ParamsChaine,
    chain_init: unsafe extern "C" fn(ParamsChaine) -> P,
    chain_add: unsafe extern "C" fn(P, P),
    init_temp: unsafe extern "C" fn(f32) -> P,
    init_min_p: unsafe extern "C" fn(f32, usize) -> P,
    init_dist: unsafe extern "C" fn(u32) -> P,
    init_greedy: unsafe extern "C" fn() -> P,
    sampler_sample: unsafe extern "C" fn(P, P, i32) -> i32,
    sampler_free: unsafe extern "C" fn(P),
    mtmd_default_marker: unsafe extern "C" fn() -> *const c_char,
    mtmd_params_default: unsafe extern "C" fn() -> ParamsMtmd,
    mtmd_init_from_file: unsafe extern "C" fn(*const c_char, P, ParamsMtmd) -> P,
    mtmd_free: unsafe extern "C" fn(P),
    mtmd_bitmap_init: unsafe extern "C" fn(u32, u32, *const u8) -> P,
    mtmd_bitmap_free: unsafe extern "C" fn(P),
    mtmd_chunks_init: unsafe extern "C" fn() -> P,
    mtmd_chunks_free: unsafe extern "C" fn(P),
    mtmd_tokenize: unsafe extern "C" fn(P, P, *const TexteMtmd, *const P, usize) -> i32,
    mtmd_eval_chunks: unsafe extern "C" fn(P, P, P, i32, i32, i32, bool, *mut i32) -> i32,
    _bibliotheques: Vec<Library>,
}

unsafe fn symbole<T: Copy>(libs: &[Library], nom: &str) -> Result<T, String> {
    let c = format!("{nom}\0");
    for lib in libs.iter().rev() {
        if let Ok(s) = lib.get::<T>(c.as_bytes()) {
            return Ok(*s);
        }
    }
    Err(format!("fonction {nom} absente du moteur"))
}

impl Api {
    unsafe fn charger(dossier: &Path) -> Result<Self, String> {
        let mut libs = Vec::new();
        for nom in BIBLIOTHEQUES {
            libs.push(ouvrir(&dossier.join(nom))?);
        }
        let api = Api {
            backend_init: symbole(&libs, "llama_backend_init")?,
            load_all_from_path: symbole(&libs, "ggml_backend_load_all_from_path")?,
            model_default_params: symbole(&libs, "llama_model_default_params")?,
            context_default_params: symbole(&libs, "llama_context_default_params")?,
            model_load_from_file: symbole(&libs, "llama_model_load_from_file")?,
            model_free: symbole(&libs, "llama_model_free")?,
            init_from_model: symbole(&libs, "llama_init_from_model")?,
            free: symbole(&libs, "llama_free")?,
            model_get_vocab: symbole(&libs, "llama_model_get_vocab")?,
            model_chat_template: symbole(&libs, "llama_model_chat_template")?,
            chat_apply_template: symbole(&libs, "llama_chat_apply_template")?,
            tokenize: symbole(&libs, "llama_tokenize")?,
            token_to_piece: symbole(&libs, "llama_token_to_piece")?,
            batch_get_one: symbole(&libs, "llama_batch_get_one")?,
            decode: symbole(&libs, "llama_decode")?,
            get_memory: symbole(&libs, "llama_get_memory")?,
            memory_clear: symbole(&libs, "llama_memory_clear")?,
            memory_seq_rm: symbole(&libs, "llama_memory_seq_rm")?,
            state_seq_get_size: symbole(&libs, "llama_state_seq_get_size")?,
            state_seq_get_data: symbole(&libs, "llama_state_seq_get_data")?,
            state_seq_set_data: symbole(&libs, "llama_state_seq_set_data")?,
            vocab_is_eog: symbole(&libs, "llama_vocab_is_eog")?,
            n_ctx: symbole(&libs, "llama_n_ctx")?,
            n_batch: symbole(&libs, "llama_n_batch")?,
            chain_default_params: symbole(&libs, "llama_sampler_chain_default_params")?,
            chain_init: symbole(&libs, "llama_sampler_chain_init")?,
            chain_add: symbole(&libs, "llama_sampler_chain_add")?,
            init_temp: symbole(&libs, "llama_sampler_init_temp")?,
            init_min_p: symbole(&libs, "llama_sampler_init_min_p")?,
            init_dist: symbole(&libs, "llama_sampler_init_dist")?,
            init_greedy: symbole(&libs, "llama_sampler_init_greedy")?,
            sampler_sample: symbole(&libs, "llama_sampler_sample")?,
            sampler_free: symbole(&libs, "llama_sampler_free")?,
            mtmd_default_marker: symbole(&libs, "mtmd_default_marker")?,
            mtmd_params_default: symbole(&libs, "mtmd_context_params_default")?,
            mtmd_init_from_file: symbole(&libs, "mtmd_init_from_file")?,
            mtmd_free: symbole(&libs, "mtmd_free")?,
            mtmd_bitmap_init: symbole(&libs, "mtmd_bitmap_init")?,
            mtmd_bitmap_free: symbole(&libs, "mtmd_bitmap_free")?,
            mtmd_chunks_init: symbole(&libs, "mtmd_input_chunks_init")?,
            mtmd_chunks_free: symbole(&libs, "mtmd_input_chunks_free")?,
            mtmd_tokenize: symbole(&libs, "mtmd_tokenize")?,
            mtmd_eval_chunks: symbole(&libs, "mtmd_helper_eval_chunks")?,
            _bibliotheques: libs,
        };
        (api.backend_init)();
        let dossier_c = CString::new(dossier.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
        (api.load_all_from_path)(dossier_c.as_ptr());
        Ok(api)
    }
}

#[cfg(unix)]
unsafe fn ouvrir(chemin: &Path) -> Result<Library, String> {
    libloading::os::unix::Library::open(Some(chemin), libloading::os::unix::RTLD_NOW | libloading::os::unix::RTLD_GLOBAL).map(Library::from).map_err(|e| format!("chargement de {} impossible : {e}", chemin.display()))
}

#[cfg(not(unix))]
unsafe fn ouvrir(chemin: &Path) -> Result<Library, String> {
    Library::new(chemin).map_err(|e| format!("chargement de {} impossible : {e}", chemin.display()))
}

static API: OnceLock<Api> = OnceLock::new();

fn api(dossier: &Path) -> Result<&'static Api, String> {
    if let Some(a) = API.get() {
        return Ok(a);
    }
    let a = unsafe { Api::charger(dossier) }?;
    Ok(API.get_or_init(|| a))
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Config {
    pub modele: PathBuf,
    pub projecteur: Option<PathBuf>,
    pub contexte: u32,
}

pub struct Moteur {
    api: &'static Api,
    pub config: Config,
    modele: P,
    contexte: P,
    mtmd: P,
    cache: Vec<i32>,
    pub conversation: Option<String>,
}

unsafe impl Send for Moteur {}

impl Drop for Moteur {
    fn drop(&mut self) {
        unsafe {
            if !self.mtmd.is_null() {
                (self.api.mtmd_free)(self.mtmd);
            }
            if !self.contexte.is_null() {
                (self.api.free)(self.contexte);
            }
            if !self.modele.is_null() {
                (self.api.model_free)(self.modele);
            }
        }
    }
}

fn chemin_c(p: &Path) -> Result<CString, String> {
    CString::new(p.to_string_lossy().as_bytes()).map_err(|e| e.to_string())
}

pub struct Image {
    pub largeur: u32,
    pub hauteur: u32,
    pub rgb: Vec<u8>,
}

pub fn image_depuis_url(url: &str) -> Result<Image, String> {
    let donnees = url.split_once(";base64,").map(|(_, d)| d).ok_or("image jointe illisible")?;
    let octets = STANDARD.decode(donnees).map_err(|e| e.to_string())?;
    let img = image::load_from_memory(&octets).map_err(|e| format!("image jointe illisible : {e}"))?.into_rgb8();
    Ok(Image { largeur: img.width(), hauteur: img.height(), rgb: img.into_raw() })
}

type Echanges = (Vec<(String, String)>, Vec<Image>);

pub fn messages(corps: &serde_json::Value, marqueur: &str) -> Result<Echanges, String> {
    let mut sortie = Vec::new();
    let mut images = Vec::new();
    for m in corps["messages"].as_array().ok_or("messages absents")? {
        let role = m["role"].as_str().unwrap_or("user").to_string();
        let contenu = match &m["content"] {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Array(parts) => {
                let mut prefixe = String::new();
                let mut texte = Vec::new();
                for p in parts {
                    match p["type"].as_str() {
                        Some("image_url") => {
                            images.push(image_depuis_url(p["image_url"]["url"].as_str().unwrap_or_default())?);
                            prefixe.push_str(marqueur);
                            prefixe.push('\n');
                        }
                        _ => texte.push(p["text"].as_str().unwrap_or_default().to_string()),
                    }
                }
                prefixe + &texte.join("\n")
            }
            _ => String::new(),
        };
        sortie.push((role, contenu));
    }
    Ok((sortie, images))
}

fn decouper_etat(etat: &[u8]) -> Option<(Vec<i32>, &[u8])> {
    let n = u32::from_le_bytes(etat.get(..4)?.try_into().ok()?) as usize;
    let fin = 4 + n.checked_mul(4)?;
    let jetons = etat.get(4..fin)?.chunks_exact(4).map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    Some((jetons, etat.get(fin..)?))
}

pub fn prefixe_commun(a: &[i32], b: &[i32]) -> usize {
    a.iter().zip(b).take_while(|(x, y)| x == y).count()
}

#[derive(Default)]
pub struct Decoupe {
    octets: Vec<u8>,
    texte: String,
    pensee: Option<bool>,
}

impl Decoupe {
    pub fn pousser(&mut self, octets: &[u8]) -> Vec<Morceau> {
        self.octets.extend_from_slice(octets);
        let mut valide = 0;
        while let Err(e) = std::str::from_utf8(&self.octets[valide..]) {
            match e.error_len() {
                Some(n) => valide += e.valid_up_to() + n,
                None => break,
            }
        }
        let valide = match std::str::from_utf8(&self.octets[valide..]) {
            Ok(s) => valide + s.len(),
            Err(e) => valide + e.valid_up_to(),
        };
        let lu: Vec<u8> = self.octets.drain(..valide).collect();
        self.texte.push_str(&String::from_utf8_lossy(&lu));
        self.vider(false)
    }

    pub fn finir(&mut self) -> Vec<Morceau> {
        let reste = std::mem::take(&mut self.octets);
        self.texte.push_str(&String::from_utf8_lossy(&reste));
        self.vider(true)
    }

    fn vider(&mut self, fin: bool) -> Vec<Morceau> {
        let mut sortie = Vec::new();
        loop {
            match self.pensee {
                None => {
                    let debut = self.texte.trim_start();
                    if let Some(reste) = debut.strip_prefix("<think>") {
                        self.texte = reste.to_string();
                        self.pensee = Some(true);
                    } else if !fin && "<think>".starts_with(debut) {
                        return sortie;
                    } else {
                        self.pensee = Some(false);
                    }
                }
                Some(true) => {
                    if let Some(i) = self.texte.find("</think>") {
                        let pense: String = self.texte.drain(..i).collect();
                        self.texte.drain(.."</think>".len());
                        self.texte = self.texte.trim_start().to_string();
                        if !pense.is_empty() {
                            sortie.push(Morceau { genre: "reflexion", texte: pense });
                        }
                        self.pensee = Some(false);
                    } else {
                        let garde = if fin { 0 } else { (1.."</think>".len()).rev().find(|&n| self.texte.ends_with(&"</think>"[..n])).unwrap_or(0) };
                        let coupe = self.texte.len() - garde;
                        if coupe > 0 {
                            sortie.push(Morceau { genre: "reflexion", texte: self.texte.drain(..coupe).collect() });
                        }
                        return sortie;
                    }
                }
                Some(false) => {
                    if !self.texte.is_empty() {
                        sortie.push(Morceau { genre: "texte", texte: std::mem::take(&mut self.texte) });
                    }
                    return sortie;
                }
            }
        }
    }
}

impl Moteur {
    pub fn charger(dossier: &Path, config: Config) -> Result<Self, String> {
        let api = api(dossier)?;
        unsafe {
            let mut pm = (api.model_default_params)();
            pm.n_gpu_layers = 0;
            let chemin = chemin_c(&config.modele)?;
            let modele = (api.model_load_from_file)(chemin.as_ptr(), pm);
            if modele.is_null() {
                return Err("modèle illisible ou mémoire insuffisante".into());
            }
            let mut moteur = Moteur { api, config, modele, contexte: null_mut(), mtmd: null_mut(), cache: Vec::new(), conversation: None };
            let mut pc = (api.context_default_params)();
            pc.n_ctx = moteur.config.contexte;
            pc.n_batch = 512;
            pc.n_threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8) as i32);
            pc.n_threads_batch = pc.n_threads;
            moteur.contexte = (api.init_from_model)(modele, pc);
            if moteur.contexte.is_null() {
                return Err("contexte impossible à créer : mémoire insuffisante, réduis la taille du contexte".into());
            }
            if let Some(p) = &moteur.config.projecteur {
                let chemin = chemin_c(p)?;
                let mut pp = (api.mtmd_params_default)();
                pp.use_gpu = false;
                pp.n_threads = pc.n_threads;
                moteur.mtmd = (api.mtmd_init_from_file)(chemin.as_ptr(), modele, pp);
                if moteur.mtmd.is_null() {
                    return Err("projecteur (mmproj) incompatible avec ce modèle".into());
                }
            }
            Ok(moteur)
        }
    }

    pub fn signature(&self) -> String {
        format!("{}|{}", self.config.modele.display(), self.config.projecteur.as_deref().map(|p| p.display().to_string()).unwrap_or_default())
    }

    pub fn exporter(&self) -> Option<Vec<u8>> {
        if self.cache.is_empty() {
            return None;
        }
        let mut sortie = Vec::new();
        sortie.extend((self.cache.len() as u32).to_le_bytes());
        sortie.extend(self.cache.iter().flat_map(|j| j.to_le_bytes()));
        let debut = sortie.len();
        unsafe {
            sortie.resize(debut + (self.api.state_seq_get_size)(self.contexte, 0), 0);
            let n = (self.api.state_seq_get_data)(self.contexte, sortie[debut..].as_mut_ptr(), sortie.len() - debut, 0);
            (n > 0).then(|| {
                sortie.truncate(debut + n);
                sortie
            })
        }
    }

    pub fn importer(&mut self, etat: &[u8]) -> bool {
        let Some((jetons, kv)) = decouper_etat(etat) else { return false };
        unsafe {
            let memoire = (self.api.get_memory)(self.contexte);
            (self.api.memory_clear)(memoire, true);
            if jetons.len() >= (self.api.n_ctx)(self.contexte) as usize || (self.api.state_seq_set_data)(self.contexte, kv.as_ptr(), kv.len(), 0) == 0 {
                (self.api.memory_clear)(memoire, true);
                self.cache.clear();
                return false;
            }
        }
        self.cache = jetons;
        true
    }

    fn invite(&self, messages: &[(String, String)]) -> Result<String, String> {
        let roles: Vec<CString> = messages.iter().map(|(r, _)| CString::new(r.as_str())).collect::<Result<_, _>>().map_err(|e| e.to_string())?;
        let contenus: Vec<CString> = messages.iter().map(|(_, c)| CString::new(c.replace('\0', ""))).collect::<Result<_, _>>().map_err(|e| e.to_string())?;
        let c: Vec<MessageC> = roles.iter().zip(&contenus).map(|(r, c)| MessageC { role: r.as_ptr(), content: c.as_ptr() }).collect();
        let chatml = c"chatml";
        unsafe {
            let modele = (self.api.model_chat_template)(self.modele, null());
            let essais = if modele.is_null() { vec![chatml.as_ptr()] } else { vec![modele, chatml.as_ptr()] };
            let mut tampon = vec![0u8; contenus.iter().map(|c| c.as_bytes().len()).sum::<usize>() * 2 + 1024];
            for gabarit in essais {
                let mut n = (self.api.chat_apply_template)(gabarit, c.as_ptr(), c.len(), true, tampon.as_mut_ptr().cast(), tampon.len() as i32);
                if n > 0 && n as usize > tampon.len() {
                    tampon.resize(n as usize + 1, 0);
                    n = (self.api.chat_apply_template)(gabarit, c.as_ptr(), c.len(), true, tampon.as_mut_ptr().cast(), tampon.len() as i32);
                }
                if n >= 0 {
                    return Ok(String::from_utf8_lossy(&tampon[..n as usize]).into_owned());
                }
            }
        }
        Err("gabarit de discussion du modèle non pris en charge".into())
    }

    fn jetons(&self, texte: &str) -> Result<Vec<i32>, String> {
        unsafe {
            let vocab = (self.api.model_get_vocab)(self.modele);
            let mut jetons = vec![0i32; texte.len() + 16];
            let mut n = (self.api.tokenize)(vocab, texte.as_ptr().cast(), texte.len() as i32, jetons.as_mut_ptr(), jetons.len() as i32, true, true);
            if n < 0 {
                jetons.resize((-n) as usize, 0);
                n = (self.api.tokenize)(vocab, texte.as_ptr().cast(), texte.len() as i32, jetons.as_mut_ptr(), jetons.len() as i32, true, true);
            }
            if n < 0 {
                return Err("découpage du texte impossible".into());
            }
            jetons.truncate(n as usize);
            Ok(jetons)
        }
    }

    unsafe fn decoder(&mut self, jetons: &mut [i32]) -> Result<(), String> {
        let lot = (self.api.n_batch)(self.contexte).max(1) as usize;
        for morceau in jetons.chunks_mut(lot) {
            let n = morceau.len() as i32;
            if (self.api.decode)(self.contexte, (self.api.batch_get_one)(morceau.as_mut_ptr(), n)) != 0 {
                self.cache.clear();
                return Err("le moteur n’a pas pu traiter le texte (contexte plein ?)".into());
            }
            self.cache.extend_from_slice(morceau);
        }
        Ok(())
    }

    pub fn generer(&mut self, corps: &serde_json::Value, annule: &AtomicBool, mut emettre: impl FnMut(Morceau) -> Result<(), String>) -> Result<(), String> {
        let marqueur = unsafe { CStr::from_ptr((self.api.mtmd_default_marker)()).to_string_lossy().into_owned() };
        let (messages, images) = messages(corps, &marqueur)?;
        if !images.is_empty() && self.mtmd.is_null() {
            return Err("ce modèle ne lit pas les images : ajoute son projecteur (mmproj)".into());
        }
        let invite = self.invite(&messages)?;
        let n_ctx = unsafe { (self.api.n_ctx)(self.contexte) } as usize;
        unsafe {
            let memoire = (self.api.get_memory)(self.contexte);
            if images.is_empty() {
                let mut jetons = self.jetons(&invite)?;
                if jetons.len() + 8 >= n_ctx {
                    return Err(format!("la discussion ({} jetons) dépasse le contexte ({n_ctx}) : commence une nouvelle discussion ou agrandis le contexte", jetons.len()));
                }
                let commun = prefixe_commun(&self.cache, &jetons).min(jetons.len() - 1);
                if !(self.api.memory_seq_rm)(memoire, 0, commun as i32, -1) {
                    (self.api.memory_clear)(memoire, true);
                    self.cache.clear();
                }
                self.cache.truncate(commun.min(self.cache.len()));
                let debut = self.cache.len();
                self.decoder(&mut jetons[debut..])?;
            } else {
                (self.api.memory_clear)(memoire, true);
                self.cache.clear();
                let bitmaps: Vec<P> = images.iter().map(|i| (self.api.mtmd_bitmap_init)(i.largeur, i.hauteur, i.rgb.as_ptr())).collect();
                let morceaux = (self.api.mtmd_chunks_init)();
                let texte = CString::new(invite.replace('\0', "")).map_err(|e| e.to_string())?;
                let entree = TexteMtmd { text: texte.as_ptr(), text_len: texte.as_bytes().len(), add_special: true, parse_special: true };
                let mut resultat = (self.api.mtmd_tokenize)(self.mtmd, morceaux, &entree, bitmaps.as_ptr(), bitmaps.len());
                let mut position = 0i32;
                if resultat == 0 {
                    resultat = (self.api.mtmd_eval_chunks)(self.mtmd, self.contexte, morceaux, 0, 0, (self.api.n_batch)(self.contexte) as i32, true, &mut position);
                }
                (self.api.mtmd_chunks_free)(morceaux);
                bitmaps.into_iter().for_each(|b| (self.api.mtmd_bitmap_free)(b));
                if resultat != 0 {
                    (self.api.memory_clear)(memoire, true);
                    return Err(format!("lecture de l’image impossible (code {resultat}) : contexte trop petit ?"));
                }
                self.cache.resize(position.max(0) as usize, -1);
            }
            let temperature = corps["temperature"].as_f64().unwrap_or(0.7) as f32;
            let chaine = (self.api.chain_init)((self.api.chain_default_params)());
            if temperature <= 0.0 {
                (self.api.chain_add)(chaine, (self.api.init_greedy)());
            } else {
                (self.api.chain_add)(chaine, (self.api.init_min_p)(0.05, 1));
                (self.api.chain_add)(chaine, (self.api.init_temp)(temperature));
                (self.api.chain_add)(chaine, (self.api.init_dist)(0xFFFF_FFFF));
            }
            let resultat = self.boucle(chaine, n_ctx, annule, &mut emettre);
            (self.api.sampler_free)(chaine);
            resultat
        }
    }

    unsafe fn boucle(&mut self, chaine: P, n_ctx: usize, annule: &AtomicBool, emettre: &mut impl FnMut(Morceau) -> Result<(), String>) -> Result<(), String> {
        let vocab = (self.api.model_get_vocab)(self.modele);
        let mut decoupe = Decoupe::default();
        let mut piece = vec![0u8; 256];
        let debut = std::time::Instant::now();
        let mut produits = 0u32;
        while self.cache.len() < n_ctx && !arrete(annule) {
            let jeton = (self.api.sampler_sample)(chaine, self.contexte, -1);
            if (self.api.vocab_is_eog)(vocab, jeton) {
                break;
            }
            let n = (self.api.token_to_piece)(vocab, jeton, piece.as_mut_ptr().cast(), piece.len() as i32, 0, false);
            for m in decoupe.pousser(&piece[..n.max(0) as usize]) {
                emettre(m)?;
            }
            self.decoder(&mut [jeton])?;
            produits += 1;
        }
        for m in decoupe.finir() {
            emettre(m)?;
        }
        let vitesse = f64::from(produits) / debut.elapsed().as_secs_f64().max(1e-3);
        emettre(Morceau { genre: "stats", texte: serde_json::json!({ "utilise": self.cache.len(), "contexte": n_ctx, "vitesse": vitesse }).to_string() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structures_identiques_a_llama_h() {
        assert_eq!(std::mem::size_of::<ParamsModele>(), 80);
        assert_eq!(std::mem::size_of::<ParamsContexte>(), 176);
        use std::mem::offset_of;
        assert_eq!([offset_of!(ParamsModele, n_gpu_layers), offset_of!(ParamsModele, tensor_split), offset_of!(ParamsModele, kv_overrides), offset_of!(ParamsModele, vocab_only), offset_of!(ParamsModele, load_mtp)], [16, 40, 64, 72, 77]);
        let c = [
            offset_of!(ParamsContexte, n_threads), offset_of!(ParamsContexte, flash_attn_type), offset_of!(ParamsContexte, yarn_orig_ctx), offset_of!(ParamsContexte, cb_eval),
            offset_of!(ParamsContexte, type_k), offset_of!(ParamsContexte, moe_cache_size), offset_of!(ParamsContexte, moe_cache_cpu_share), offset_of!(ParamsContexte, abort_callback),
            offset_of!(ParamsContexte, embeddings), offset_of!(ParamsContexte, kv_unified), offset_of!(ParamsContexte, samplers), offset_of!(ParamsContexte, ctx_other),
        ];
        assert_eq!(c, [28, 52, 80, 88, 104, 112, 120, 128, 144, 149, 152, 168]);
        let m = [
            offset_of!(ParamsMtmd, device), offset_of!(ParamsMtmd, n_threads), offset_of!(ParamsMtmd, media_marker), offset_of!(ParamsMtmd, warmup),
            offset_of!(ParamsMtmd, image_max_tokens), offset_of!(ParamsMtmd, batch_max_tokens), offset_of!(ParamsMtmd, progress_callback_user_data),
        ];
        assert_eq!(m, [8, 20, 32, 44, 52, 72, 88]);
        assert_eq!(std::mem::size_of::<ParamsMtmd>(), 96);
        assert_eq!(std::mem::size_of::<Lot>(), 56);
        assert_eq!(std::mem::size_of::<TexteMtmd>(), 24);
    }

    #[test]
    fn reflexion_separee_meme_coupee() {
        let mut d = Decoupe::default();
        let mut tout = Vec::new();
        for bout in ["<thi", "nk>je ", "pense</th", "ink>\n\nRé", "ponse"] {
            tout.extend(d.pousser(bout.as_bytes()));
        }
        tout.extend(d.finir());
        let reflexion: String = tout.iter().filter(|m| m.genre == "reflexion").map(|m| m.texte.as_str()).collect();
        let texte: String = tout.iter().filter(|m| m.genre == "texte").map(|m| m.texte.as_str()).collect();
        assert_eq!((reflexion.as_str(), texte.as_str()), ("je pense", "Réponse"));
    }

    #[test]
    fn octets_invalides_remplaces() {
        let mut d = Decoupe::default();
        let mut tout = d.pousser(&[0xff, b'a', 0xc3]);
        tout.extend(d.finir());
        let texte: String = tout.iter().map(|m| m.texte.as_str()).collect();
        assert_eq!(texte, "\u{fffd}a\u{fffd}");
    }

    #[test]
    fn utf8_coupe_entre_deux_jetons() {
        let mut d = Decoupe::default();
        let e = "é".as_bytes();
        assert!(d.pousser(&e[..1]).is_empty());
        assert_eq!(d.pousser(&e[1..]), vec![Morceau { genre: "texte", texte: "é".into() }]);
        let mut d = Decoupe::default();
        assert_eq!(d.pousser(b"<t"), vec![]);
        assert_eq!(d.finir(), vec![Morceau { genre: "texte", texte: "<t".into() }]);
    }

    #[test]
    fn messages_avec_images() {
        let mut png = Vec::new();
        image::RgbImage::new(2, 3).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let url = format!("data:image/png;base64,{}", STANDARD.encode(&png));
        let corps = serde_json::json!({ "messages": [
            { "role": "system", "content": "Sois bref." },
            { "role": "user", "content": [{ "type": "text", "text": "Décris" }, { "type": "image_url", "image_url": { "url": url } }] },
        ]});
        let (m, images) = messages(&corps, "<__media__>").unwrap();
        assert_eq!(m, vec![("system".into(), "Sois bref.".into()), ("user".into(), "<__media__>\nDécris".into())]);
        assert_eq!((images[0].largeur, images[0].hauteur, images[0].rgb.len()), (2, 3, 18));
        assert_eq!(prefixe_commun(&[1, 2, 3], &[1, 2, 4, 5]), 2);
    }

    #[test]
    fn etat_decoupe_en_jetons_et_kv() {
        let mut etat = 2u32.to_le_bytes().to_vec();
        etat.extend([7i32, -1].iter().flat_map(|j| j.to_le_bytes()));
        etat.extend(b"kv");
        assert_eq!(decouper_etat(&etat), Some((vec![7, -1], &b"kv"[..])));
        assert_eq!(decouper_etat(&etat[..7]), None);
        assert_eq!(decouper_etat(&u32::MAX.to_le_bytes()), None);
    }

    #[test]
    #[ignore = "demande les bibliothèques de llama.cpp et un modèle : IA_TEST_LIBS et IA_TEST_MODELE"]
    fn generation_reelle() {
        let libs = PathBuf::from(std::env::var("IA_TEST_LIBS").unwrap());
        let modele = PathBuf::from(std::env::var("IA_TEST_MODELE").unwrap());
        let mut m = Moteur::charger(&libs, Config { modele, projecteur: None, contexte: 512 }).unwrap();
        let annule = AtomicBool::new(false);
        let corps = serde_json::json!({ "messages": [{ "role": "user", "content": "Bonjour" }], "temperature": 0.8 });
        let mut recu = String::new();
        let mut n = 0;
        m.generer(&corps, &annule, |x| {
            recu.push_str(&x.texte);
            n += 1;
            if n >= 20 {
                annule.store(true, std::sync::atomic::Ordering::Release);
            }
            Ok(())
        })
        .unwrap();
        assert!(n > 0, "aucun jeton produit");
        let deja = m.cache.len();
        let etat = m.exporter().unwrap();
        m.cache.clear();
        assert!(m.importer(&etat));
        assert_eq!(m.cache.len(), deja);
        annule.store(false, std::sync::atomic::Ordering::Release);
        let corps = serde_json::json!({ "messages": [{ "role": "user", "content": "Bonjour" }, { "role": "assistant", "content": recu }, { "role": "user", "content": "Encore" }], "temperature": 0.0 });
        let mut n2 = 0;
        m.generer(&corps, &annule, |_| {
            n2 += 1;
            if n2 >= 5 {
                annule.store(true, std::sync::atomic::Ordering::Release);
            }
            Ok(())
        })
        .unwrap();
        assert!(m.cache.len() > deja);
    }
}
