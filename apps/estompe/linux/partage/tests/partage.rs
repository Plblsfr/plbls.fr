use futures_util::StreamExt;
use livekit::prelude::*;
use livekit::webrtc::video_stream::native::NativeVideoStream;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

const PROGRAMME: &str = env!("CARGO_BIN_EXE_plbls-partage");

fn sortie(args: &[&str]) -> Vec<u8> {
    let s = Command::new(PROGRAMME).args(args).output().unwrap();
    assert!(s.status.success(), "{}", String::from_utf8_lossy(&s.stderr));
    s.stdout
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "demande KWin, une fenêtre ouverte, un serveur LiveKit et PARTAGE_URL, PARTAGE_JETON, PARTAGE_JETON_SPECTATEUR"]
async fn partage_recu_par_un_spectateur() {
    let env = |n: &str| std::env::var(n).unwrap_or_else(|_| panic!("{n} absente"));
    let sources: Vec<serde_json::Value> = serde_json::from_slice(&sortie(&["sources"])).unwrap();
    println!("{sources:#?}");
    for genre in ["screen", "window"] {
        let id = sources.iter().find(|s| s["kind"] == genre).unwrap()["id"].as_str().unwrap();
        assert_eq!(sortie(&["apercu", id])[..2], [0xff, 0xd8]);
        let (_spectateur, mut evenements) = Room::connect(&env("PARTAGE_URL"), &env("PARTAGE_JETON_SPECTATEUR"), RoomOptions::default()).await.unwrap();
        let mut partage = Command::new(PROGRAMME).arg("publier").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let demande = serde_json::json!({ "url": env("PARTAGE_URL"), "token": env("PARTAGE_JETON"), "id": id, "fps": 30, "height": 480, "bitrate": 3_000_000, "motion": false });
        writeln!(partage.stdin.as_mut().unwrap(), "{demande}").unwrap();
        let mut mode = String::new();
        BufReader::new(partage.stdout.as_mut().unwrap()).read_line(&mut mode).unwrap();
        let piste = loop {
            if let RoomEvent::TrackSubscribed { track: RemoteTrack::Video(v), .. } = evenements.recv().await.unwrap() {
                break v;
            }
        };
        let image = NativeVideoStream::new(piste.rtc_track()).next().await.unwrap();
        println!("{genre} : {}, reçu {} × {}", mode.trim(), image.buffer.width(), image.buffer.height());
        assert!(image.buffer.height() <= 480);
        drop(partage.stdin.take());
        assert!(partage.wait().unwrap().success());
    }
}
