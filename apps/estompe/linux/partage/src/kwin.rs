use serde::Serialize;
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_output, wl_registry};
use wayland_client::{delegate_noop, event_created_child, Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};
use wayland_protocols_plasma::output_order::v1::client::kde_output_order_v1::{self, KdeOutputOrderV1};
use wayland_protocols_plasma::plasma_window_management::client::org_kde_plasma_stacking_order::OrgKdePlasmaStackingOrder;
use wayland_protocols_plasma::plasma_window_management::client::org_kde_plasma_window::{self, OrgKdePlasmaWindow};
use wayland_protocols_plasma::plasma_window_management::client::org_kde_plasma_window_management::{self, OrgKdePlasmaWindowManagement, State};
use wayland_protocols_plasma::screencast::v1::client::zkde_screencast_stream_unstable_v1::{self, ZkdeScreencastStreamUnstableV1};
use wayland_protocols_plasma::screencast::v1::client::zkde_screencast_unstable_v1::{Pointer, ZkdeScreencastUnstableV1};

const ECRAN: &str = "ecran:";
const FENETRE: &str = "fenetre:";

#[derive(Serialize, Debug, PartialEq)]
pub struct Source {
    pub id: String,
    pub kind: &'static str,
    pub title: String,
    pub app: String,
    pub width: i32,
    pub height: i32,
}

#[derive(Default, Clone)]
struct Ecran {
    sortie: Option<wl_output::WlOutput>,
    nom: String,
    description: String,
    taille: (i32, i32),
}

#[derive(Default, Clone)]
struct Fenetre {
    uuid: String,
    titre: String,
    app: String,
    pid: u32,
    etat: u32,
    taille: (i32, i32),
}

#[derive(Default, PartialEq)]
enum Flux {
    #[default]
    Attendu,
    Ouvert(u32),
    Fini(String),
}

#[derive(Default)]
struct Etat {
    ecrans: Vec<Ecran>,
    fenetres: Vec<Fenetre>,
    principal: Option<String>,
    flux: Flux,
}

pub struct Kwin {
    file: EventQueue<Etat>,
    etat: Etat,
    capture: ZkdeScreencastUnstableV1,
}

fn sources(etat: &Etat, exclu: Option<u32>) -> Vec<Source> {
    let ecrans = etat.ecrans.iter().map(|e| {
        let titre = if e.description.is_empty() { &e.nom } else { &e.description };
        let suite = if etat.principal.as_ref() == Some(&e.nom) { " (principal)" } else { "" };
        Source { id: format!("{ECRAN}{}", e.nom), kind: "screen", title: format!("{titre}{suite}"), app: String::new(), width: e.taille.0, height: e.taille.1 }
    });
    let fenetres = etat.fenetres.iter().filter(|f| f.etat & State::Skiptaskbar as u32 == 0 && Some(f.pid) != exclu && !f.titre.is_empty()).map(|f| Source {
        id: format!("{FENETRE}{}", f.uuid),
        kind: "window",
        title: f.titre.clone(),
        app: f.app.clone(),
        width: f.taille.0,
        height: f.taille.1,
    });
    ecrans.chain(fenetres).collect()
}

impl Kwin {
    pub fn connecter() -> Result<Self, String> {
        let connexion = Connection::connect_to_env().map_err(|e| e.to_string())?;
        let (globaux, mut file) = registry_queue_init::<Etat>(&connexion).map_err(|e| e.to_string())?;
        let qh = file.handle();
        let capture = globaux.bind(&qh, 1..=1, ()).map_err(|e| format!("capture refusée par KWin : {e}"))?;
        let _: OrgKdePlasmaWindowManagement = globaux.bind(&qh, 13..=16, ()).map_err(|e| format!("liste des fenêtres refusée par KWin : {e}"))?;
        let _ = globaux.bind::<KdeOutputOrderV1, _, _>(&qh, 1..=1, ());
        let mut etat = Etat::default();
        globaux.contents().with_list(|liste| {
            for g in liste.iter().filter(|g| g.interface == wl_output::WlOutput::interface().name) {
                let sortie = globaux.registry().bind(g.name, g.version.min(4), &qh, etat.ecrans.len());
                etat.ecrans.push(Ecran { sortie: Some(sortie), ..Default::default() });
            }
        });
        for _ in 0..2 {
            file.roundtrip(&mut etat).map_err(|e| e.to_string())?;
        }
        Ok(Self { file, etat, capture })
    }

    pub fn sources(&self, exclu: Option<u32>) -> Vec<Source> {
        sources(&self.etat, exclu)
    }

    pub fn ouvrir(&mut self, id: &str) -> Result<u32, String> {
        let qh = self.file.handle();
        if let Some(nom) = id.strip_prefix(ECRAN) {
            let sortie = self.etat.ecrans.iter().find(|e| e.nom == nom).and_then(|e| e.sortie.as_ref()).ok_or("écran introuvable")?;
            self.capture.stream_output(sortie, Pointer::Embedded as u32, &qh, ());
        } else {
            let uuid = id.strip_prefix(FENETRE).filter(|u| self.etat.fenetres.iter().any(|f| f.uuid == *u)).ok_or("fenêtre introuvable")?;
            self.capture.stream_window(uuid.into(), Pointer::Embedded as u32, &qh, ());
        }
        loop {
            match &self.etat.flux {
                Flux::Attendu => self.file.blocking_dispatch(&mut self.etat).map_err(|e| e.to_string())?,
                Flux::Ouvert(noeud) => return Ok(*noeud),
                Flux::Fini(e) => return Err(e.clone()),
            };
        }
    }

    pub fn attendre_la_fin(mut self) {
        while !matches!(self.etat.flux, Flux::Fini(_)) && self.file.blocking_dispatch(&mut self.etat).is_ok() {}
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Etat {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<wl_output::WlOutput, usize> for Etat {
    fn event(etat: &mut Self, _: &wl_output::WlOutput, e: wl_output::Event, i: &usize, _: &Connection, _: &QueueHandle<Self>) {
        let Some(ecran) = etat.ecrans.get_mut(*i) else { return };
        match e {
            wl_output::Event::Name { name } => ecran.nom = name,
            wl_output::Event::Description { description } => ecran.description = description,
            wl_output::Event::Mode { flags: WEnum::Value(f), width, height, .. } if f.contains(wl_output::Mode::Current) => ecran.taille = (width, height),
            _ => {}
        }
    }
}

impl Dispatch<KdeOutputOrderV1, ()> for Etat {
    fn event(etat: &mut Self, _: &KdeOutputOrderV1, e: kde_output_order_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let kde_output_order_v1::Event::Output { output_name } = e {
            etat.principal.get_or_insert(output_name);
        }
    }
}

impl Dispatch<OrgKdePlasmaWindowManagement, ()> for Etat {
    fn event(etat: &mut Self, gestion: &OrgKdePlasmaWindowManagement, e: org_kde_plasma_window_management::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let org_kde_plasma_window_management::Event::WindowWithUuid { uuid, .. } = e {
            gestion.get_window_by_uuid(uuid.clone(), qh, etat.fenetres.len());
            etat.fenetres.push(Fenetre { uuid, ..Default::default() });
        }
    }
}

impl Dispatch<OrgKdePlasmaWindow, usize> for Etat {
    fn event(etat: &mut Self, _: &OrgKdePlasmaWindow, e: org_kde_plasma_window::Event, i: &usize, _: &Connection, _: &QueueHandle<Self>) {
        let Some(f) = etat.fenetres.get_mut(*i) else { return };
        match e {
            org_kde_plasma_window::Event::TitleChanged { title } => f.titre = title,
            org_kde_plasma_window::Event::AppIdChanged { app_id } => f.app = app_id,
            org_kde_plasma_window::Event::PidChanged { pid } => f.pid = pid,
            org_kde_plasma_window::Event::StateChanged { flags } => f.etat = flags,
            org_kde_plasma_window::Event::Geometry { width, height, .. } => f.taille = (width as i32, height as i32),
            _ => {}
        }
    }

    event_created_child!(Etat, OrgKdePlasmaWindow, []);
}

impl Dispatch<ZkdeScreencastStreamUnstableV1, ()> for Etat {
    fn event(etat: &mut Self, _: &ZkdeScreencastStreamUnstableV1, e: zkde_screencast_stream_unstable_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        etat.flux = match e {
            zkde_screencast_stream_unstable_v1::Event::Created { node } => Flux::Ouvert(node),
            zkde_screencast_stream_unstable_v1::Event::Failed { error } => Flux::Fini(error),
            _ => Flux::Fini("capture arrêtée par KWin".into()),
        };
    }
}

delegate_noop!(Etat: ignore ZkdeScreencastUnstableV1);
delegate_noop!(Etat: ignore OrgKdePlasmaStackingOrder);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liste_sans_plbls_ni_barre_des_taches() {
        let fenetre = |uuid: &str, titre: &str, pid, etat| Fenetre { uuid: uuid.into(), titre: titre.into(), app: "app".into(), pid, etat, taille: (800, 600) };
        let ecran = |nom: &str, description: &str| Ecran { nom: nom.into(), description: description.into(), taille: (1920, 1080), ..Default::default() };
        let etat = Etat {
            ecrans: vec![ecran("DP-1", "Écran du salon"), ecran("DP-2", "")],
            fenetres: vec![fenetre("a", "Notes", 1, 0), fenetre("b", "Plbls", 2, 0), fenetre("c", "Barre", 3, State::Skiptaskbar as u32), fenetre("d", "", 4, 0)],
            principal: Some("DP-1".into()),
            ..Default::default()
        };
        let liste = sources(&etat, Some(2));
        assert_eq!(liste.iter().map(|s| (s.id.as_str(), s.title.as_str())).collect::<Vec<_>>(), [("ecran:DP-1", "Écran du salon (principal)"), ("ecran:DP-2", "DP-2"), ("fenetre:a", "Notes")]);
    }
}
