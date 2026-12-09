# UI review page

A development tool for reviewing SolidCraft's own interface: it runs the real web build and lets
you mark up its UI. It is not part of the app and never ships with it.

It must be served from the same site as the web build, because it reaches the app through
`window.solidcraft` (`docs/browser-api.md`). The fork Pages workflow (`fork-pages.yml`) publishes
it at `https://<owner>.github.io/solidcraft/ui-review/`, beside `app-edge/` and `app-preview/`.

## Using it

- **Use app**: work in SolidCraft as usual. Drag, resize, collapse, open or close its panels; the
  side list shows how the panel layout differs from the starting layout (`layout.get`).
  *Set as starting layout* takes the layout as it is now as the starting point.
- **Mark** (or press M): drag a box over any part of the UI. The tool records the named UI
  elements inside it (`ui.handles`: toolbar buttons, ribbon tabs and panels, browser rows,
  dialog buttons…), what the app was showing (`ui.inspect`), a snapshot of the box and a picture
  of the whole app. Drag the orange box, or its handles, to where and how big that part should be
  (arrow keys nudge it; Alt+arrows resize; Shift moves 10 at a time), pick the kind of change
  and write what should change. Delete removes the selected note.
- **Export**: a Markdown summary to paste, or a `.json` file with every note, its picture with the
  note drawn on it, and the panel layouts. Give that file to whoever makes the changes.

Notes are kept in this browser between visits (`localStorage`). `?app=app-preview` opens the
preview build; `?embed=editor` opens the app as an editing embed.

In the export, `now` and `wanted` are in app points, the units `ui.handles`, `ui.click` and the
layout code use; `now_px` and `wanted_px` are page pixels of the app's frame. The two differ by
the UI scale preference (`ui_scale`) and the screen's pixel ratio: `screen.pixels_per_point` gives
the factor. Both start at the frame's top left corner.

## Running it locally

Serve a web build and this folder from one site, side by side:

```sh
mkdir -p /tmp/review-site
cp -R dist/web /tmp/review-site/app-edge    # after `trunk build --release` in apps/solidcraft-web
cp -R tools/ui-review /tmp/review-site/ui-review
python3 -m http.server 8790 --directory /tmp/review-site
```

Then open `http://127.0.0.1:8790/ui-review/`.
