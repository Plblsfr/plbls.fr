#[derive(serde::Deserialize)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Demande {
    rp_id: String,
    rp_nom: String,
    compte_id: Vec<u8>,
    compte_nom: String,
    algorithmes: Vec<i32>,
    deja: Vec<Vec<u8>>,
    client: Vec<u8>,
}

#[derive(serde::Serialize)]
pub struct Cle {
    id: Vec<u8>,
    attestation: Vec<u8>,
}

#[cfg(windows)]
#[tauri::command(async)]
pub fn cle_creer(window: tauri::WebviewWindow, demande: Demande) -> Result<Cle, String> {
    let fenetre = window.hwnd().map_err(|e| e.to_string())?.0;
    unsafe { win::creer(fenetre.cast(), demande) }
}

#[cfg(not(windows))]
#[tauri::command]
pub fn cle_creer(demande: Demande) -> Result<Cle, String> {
    let _ = demande;
    Err("NotSupportedError".into())
}

#[cfg(windows)]
mod win {
    use super::{Cle, Demande};
    use windows_sys::core::{HRESULT, PCWSTR};
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Networking::WindowsWebServices::*;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

    type Creer = unsafe extern "system" fn(HWND, *const WEBAUTHN_RP_ENTITY_INFORMATION, *const WEBAUTHN_USER_ENTITY_INFORMATION, *const WEBAUTHN_COSE_CREDENTIAL_PARAMETERS, *const WEBAUTHN_CLIENT_DATA, *const WEBAUTHN_AUTHENTICATOR_MAKE_CREDENTIAL_OPTIONS, *mut *mut WEBAUTHN_CREDENTIAL_ATTESTATION) -> HRESULT;
    type Liberer = unsafe extern "system" fn(*const WEBAUTHN_CREDENTIAL_ATTESTATION);
    type NomErreur = unsafe extern "system" fn(HRESULT) -> PCWSTR;

    fn large(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    unsafe fn octets(debut: *const u8, taille: u32) -> Vec<u8> {
        if debut.is_null() {
            return Vec::new();
        }
        std::slice::from_raw_parts(debut, taille as usize).to_vec()
    }

    unsafe fn texte(p: PCWSTR) -> String {
        if p.is_null() {
            return "UnknownError".into();
        }
        let n = (0..).take_while(|i| *p.add(*i) != 0).count();
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
    }

    pub unsafe fn creer(fenetre: HWND, mut d: Demande) -> Result<Cle, String> {
        let absent = || "NotSupportedError".to_string();
        let dll = LoadLibraryExW(large("webauthn.dll").as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if dll.is_null() {
            return Err(absent());
        }
        let creer: Creer = std::mem::transmute(GetProcAddress(dll, c"WebAuthNAuthenticatorMakeCredential".as_ptr().cast()).ok_or_else(absent)?);
        let liberer: Liberer = std::mem::transmute(GetProcAddress(dll, c"WebAuthNFreeCredentialAttestation".as_ptr().cast()).ok_or_else(absent)?);
        let nom_erreur: NomErreur = std::mem::transmute(GetProcAddress(dll, c"WebAuthNGetErrorName".as_ptr().cast()).ok_or_else(absent)?);

        let (rp_id, rp_nom, compte_nom) = (large(&d.rp_id), large(&d.rp_nom), large(&d.compte_nom));
        let rp = WEBAUTHN_RP_ENTITY_INFORMATION { dwVersion: WEBAUTHN_RP_ENTITY_INFORMATION_CURRENT_VERSION, pwszId: rp_id.as_ptr(), pwszName: rp_nom.as_ptr(), pwszIcon: std::ptr::null() };
        let compte = WEBAUTHN_USER_ENTITY_INFORMATION { dwVersion: WEBAUTHN_USER_ENTITY_INFORMATION_CURRENT_VERSION, cbId: d.compte_id.len() as u32, pbId: d.compte_id.as_mut_ptr(), pwszName: compte_nom.as_ptr(), pwszIcon: std::ptr::null(), pwszDisplayName: compte_nom.as_ptr() };
        let mut algorithmes: Vec<_> = d.algorithmes.iter().map(|a| WEBAUTHN_COSE_CREDENTIAL_PARAMETER { dwVersion: WEBAUTHN_COSE_CREDENTIAL_PARAMETER_CURRENT_VERSION, pwszCredentialType: WEBAUTHN_CREDENTIAL_TYPE_PUBLIC_KEY, lAlg: *a }).collect();
        let parametres = WEBAUTHN_COSE_CREDENTIAL_PARAMETERS { cCredentialParameters: algorithmes.len() as u32, pCredentialParameters: algorithmes.as_mut_ptr() };
        let client = WEBAUTHN_CLIENT_DATA { dwVersion: WEBAUTHN_CLIENT_DATA_CURRENT_VERSION, cbClientDataJSON: d.client.len() as u32, pbClientDataJSON: d.client.as_mut_ptr(), pwszHashAlgId: WEBAUTHN_HASH_ALGORITHM_SHA_256 };
        let mut deja: Vec<_> = d.deja.iter_mut().map(|id| WEBAUTHN_CREDENTIAL_EX { dwVersion: WEBAUTHN_CREDENTIAL_EX_CURRENT_VERSION, cbId: id.len() as u32, pbId: id.as_mut_ptr(), pwszCredentialType: WEBAUTHN_CREDENTIAL_TYPE_PUBLIC_KEY, dwTransports: 0 }).collect();
        let mut pointeurs: Vec<*mut WEBAUTHN_CREDENTIAL_EX> = deja.iter_mut().map(|c| c as *mut _).collect();
        let mut exclues = WEBAUTHN_CREDENTIAL_LIST { cCredentials: pointeurs.len() as u32, ppCredentials: pointeurs.as_mut_ptr() };
        let mut options: WEBAUTHN_AUTHENTICATOR_MAKE_CREDENTIAL_OPTIONS = std::mem::zeroed();
        options.dwVersion = WEBAUTHN_AUTHENTICATOR_MAKE_CREDENTIAL_OPTIONS_VERSION_3;
        options.dwTimeoutMilliseconds = 300_000;
        options.dwAuthenticatorAttachment = WEBAUTHN_AUTHENTICATOR_ATTACHMENT_ANY;
        options.bRequireResidentKey = 1;
        options.dwUserVerificationRequirement = WEBAUTHN_USER_VERIFICATION_REQUIREMENT_REQUIRED;
        options.dwAttestationConveyancePreference = WEBAUTHN_ATTESTATION_CONVEYANCE_PREFERENCE_NONE;
        options.pExcludeCredentialList = &mut exclues;

        let mut reponse: *mut WEBAUTHN_CREDENTIAL_ATTESTATION = std::ptr::null_mut();
        let hr = creer(fenetre, &rp, &compte, &parametres, &client, &options, &mut reponse);
        if hr < 0 || reponse.is_null() {
            return Err(texte(nom_erreur(hr)));
        }
        let r = &*reponse;
        let cle = Cle { id: octets(r.pbCredentialId, r.cbCredentialId), attestation: octets(r.pbAttestationObject, r.cbAttestationObject) };
        liberer(reponse);
        Ok(cle)
    }
}
