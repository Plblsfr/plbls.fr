# Linux : PipeWire plante dès `pw_init` quand LiveKit est lié

- **Symptôme** : `plbls-partage` s'arrête sur une erreur de segmentation à l'adresse 0, dans `pipewire::init`.
- **Cause** : `libwebrtc.a` contient ses propres `pw_*`, vides tant que WebRTC n'a pas chargé PipeWire. L'éditeur de liens les préfère à ceux de `libpipewire`, quel que soit l'ordre.
- **À faire** : appeler `webrtc::InitializePipeWire` avant `pw::init`.
- **Où** : `apps/estompe/linux/partage/src/flux.rs`
