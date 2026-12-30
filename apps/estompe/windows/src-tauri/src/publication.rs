use livekit::options::{TrackPublishOptions, VideoCodec, VideoEncoding};
use livekit::track::{LocalTrack, LocalVideoTrack, TrackSource};
use livekit::webrtc::prelude::{RtcVideoSource, VideoEncoderBackend};
use livekit::webrtc::video_source::native::NativeVideoSource;
use livekit::{Room, RoomOptions};

pub async fn publier_image(url: &str, token: &str, source: NativeVideoSource, fps: u32, bitrate: u64, encodeur: VideoEncoderBackend) -> Result<Room, String> {
    let mut options = RoomOptions::default();
    options.auto_subscribe = false;
    let (room, _events) = Room::connect(url, token, options).await.map_err(|e| e.to_string())?;
    let track = LocalVideoTrack::create_video_track("écran", RtcVideoSource::Native(source));
    room.local_participant()
        .publish_track(LocalTrack::Video(track), TrackPublishOptions {
                source: TrackSource::Screenshare,
                video_codec: VideoCodec::H264,
                simulcast: false,
                video_encoding: Some(VideoEncoding { max_bitrate: bitrate, max_framerate: fps as f64 }),
                video_encoder: encodeur,
                ..Default::default()
            })
        .await
        .map_err(|e| e.to_string())?;
    Ok(room)
}
