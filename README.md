# Arena de Sal

A salt flat you can paint. A falling-sand simulation written in Rust, compiled to WebAssembly, running in the browser.

**Play it: https://lukascs.github.io/arena-de-sal/**

![A brine lake between two dunes, with painted salt sinking to the bottom](docs/salt_lake.png)

## What it does

The world is a grid of 240 by 150 cells. Each cell holds one of ten materials, and every material follows a few
small rules. Together the rules produce what happens in the salt flats of the Atacama desert:

- Salt dissolves in water and makes brine. Brine is heavier than fresh water and sinks below it.
- The sun, fire or lava boil brine away. Steam rises and a crust of salt stays behind.
- Steam falls back as fresh water. Plants drink fresh water and grow; brine kills them.
- Oil floats on water and burns. Water on lava makes stone.

Pick a material, hold the pointer down and paint. Keys 1 to 9 pick a material, the space bar pauses.

![A volcano with a lava chamber after the water above it has fallen](docs/volcano.png)

## How it is built

| Part | File | What is in it |
|---|---|---|
| Simulation | `src/lib.rs` | The whole world and its rules, about 450 lines of Rust with no dependency |
| Page | `web/index.html` | The canvas, the tool bar and about 100 lines of JavaScript |
| Tests | `src/lib.rs`, at the end | 7 tests of the rules, run with `cargo test` |
| Browser check | `tools/see_it_run.py` | Opens the page in headless Chrome, paints with the pointer, saves pictures |
| Release | `.github/workflows/pages.yml` | Tests, builds and publishes to GitHub Pages on every push |

Decisions worth a look:

- **No copying between Rust and JavaScript.** Rust writes the picture into its own memory as one 32-bit number
  per cell. JavaScript wraps that same memory in an `ImageData` and draws it. No bytes are copied per frame.
- **No heap and no dependency.** The world is one static block of memory. There is no allocator, no `wasm-bindgen`
  and no JavaScript glue file: the page calls 9 exported functions directly.
- **A 33 KB file.** The static world is all zeros at start, so it costs nothing in the file. A first version started
  the random number generator with a number other than zero; that single field forced the whole 290 KB world into
  the file. Making the start state all zeros brought the file from 320 KB to 33 KB.
- **Each cell moves at most once per step.** Every cell carries the number of the step in which it last moved.
  Without it, a grain that falls into a row not yet visited would fall again in the same step.
- **No drift to one side.** Rows are walked left to right in one step and right to left in the next.
- **The same seed gives the same world.** The random numbers come from a small xorshift generator inside the
  simulation, so a test can run the same world twice and compare it.

## Run it on your computer

Needs Rust with the WebAssembly target (`rustup target add wasm32-unknown-unknown`).

```sh
cargo test                       # the 7 tests of the rules
sh build.sh                      # builds web/arena.wasm
python -m http.server -d web     # then open http://localhost:8000
```

## Measured

On a laptop with an Intel Core Ultra 9 275HX, in Chrome: 120 frames per second at one step per frame (the limit
of the screen), with all 36,000 cells visited in every step.

## License

MIT. See `LICENSE`.
