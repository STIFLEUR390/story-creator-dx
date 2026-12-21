# Patch local de `ort-sys` 2.0.0-rc.11

Seule modification : la feature `tls-native` active le téléchargement de build
`ureq` en Rustls (`tls-rustls-no-provider` + `ureq?/rustls`) au lieu de
`native-tls`, pour que le build d'ONNX Runtime n'exige ni `pkg-config` ni les
en-têtes OpenSSL. Le comportement de `ort-sys` et de `ort` est inchangé.
