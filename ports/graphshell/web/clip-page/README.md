# Clip page

A page that opens a signed clip in any current browser, without the extension.
It is static: put it on any HTTPS host.

1. Run `sh build.sh FOLDER`. This needs the `wasm32-unknown-unknown` target and `wasm-bindgen`.
2. In Turnstone, run **Share newest signed clip** and choose the same folder. The first time, it also writes `clip-folder.toml`.
3. Put the folder online, and set `page` in `clip-folder.toml` to the web address of its `open.html`.
4. Run the command again. It copies a link such as `https://example.com/clips/open.html#knot://…`.

The host must serve `.wasm` files as `application/wasm`. For the extension to
read clips from it, it must also send `Access-Control-Allow-Origin: *`.

The part of the link after `#` stays in the browser, but the host sees which
clip file is fetched. To take a clip down, delete its `.drop` file. Copies that
people already kept stay with them.
