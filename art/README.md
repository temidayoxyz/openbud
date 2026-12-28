# Rendering the OpenBud artwork

The checked-in WebP images work offline. Rendering is an optional design task. From the repository root, use Node 24 with `@napi-rs/canvas@1.2.1` on the module path and run `node art/render.cjs /tmp/openbud-icon.png`. Use the Tauri 2 icon command on the PNG to regenerate the desktop formats.

Mint Miso anchors the wordmark. The renderer uses 24 original vector silhouettes. Blurred samples of the silhouette at several radii give the shading normal, edge light and highlights. Each shape shares an eye line for readability at sidebar size. Keep names in sync with BudAvatar.tsx because they are stored in profiles. Never rename a saved identifier without a migration.

The veil uses seeded noise, translucent curves of light and a field of stars. It is one static texture with a CSS mask. No remote font, image call, WebGL or animation loop is needed. The Geist variable Latin font is distributed under the OFL in web/public/geist-license.txt.
