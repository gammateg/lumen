[Русская версия](README.ru.md)

# Lumen 0.6

**Lumen is an AI-first engine for procedural 3D modeling and rendering with NVIDIA CUDA.** An AI agent writes a scene in a plain-text `.lum` file, checks it from the command line, and renders a PNG. The agent can then inspect the image, adjust the camera, geometry, or lighting, and render again.

| [Treehouse Real](examples/Treehouse-Real.lum) | [Tiles](examples/Tiles.lum) | [Sculpt](examples/Sculpt.lum) |
|:---:|:---:|:---:|
| [![Treehouse surrounded by foliage](examples/Treehouse-Real.png)](examples/Treehouse-Real.png) | [![Still life against a ceramic tile backsplash](examples/tiles.png)](examples/tiles.png) | [![Sculpture with smoothly blended materials](examples/Sculpt.png)](examples/Sculpt.png) |
| **0.586 s** · 53,377 shapes | **0.219 s** · 15 shapes | **1.050 s** · 68 shapes |

Rendered on an **NVIDIA GeForce RTX 5060** at **1920 × 1920** with **3 × 3 antialiasing**. Each caption shows the elapsed time for one `render` run, including writing the PNG, and the number of shapes at render time. Click an image for the full-resolution render or a title for the scene source.

## Quick start

[Download the project ZIP](https://github.com/gammateg/lumen/archive/refs/heads/main.zip), extract it, and open PowerShell in the folder containing `lumen.exe`. The bundled executable was tested on 64-bit Windows with a CUDA-capable NVIDIA GPU and driver. You can run it without installing Blender or the CUDA Toolkit.

```powershell
.\lumen.exe check examples\Tiles.lum
.\lumen.exe render examples\Tiles.lum tiles.png 1920 1920 3
```

The first command validates the scene and prints `{"ok":true,"shapes":15}`. The second saves `tiles.png` in the current folder. The last three arguments set the width, height, and antialiasing grid size.

## Working with an AI agent

Give your agent access to the [scene language reference](API.md) (in Russian), the project files, a terminal, and a PNG viewer. Lumen renders locally. Your agent reviews the images, and the engine itself never uploads them.

Try this prompt with the Tiles scene.

> Read API.md and make a copy of examples/Tiles.lum in the same folder. In the copy, change the pitcher’s turquoise glaze to warm terracotta and keep the brass details. Validate the scene, inspect the preview, and render the final image at 1920 × 1920.

To preview changes as you work, run `watch` in a separate terminal.

```powershell
.\lumen.exe watch examples\Tiles.lum preview.png 800 800 2
```

Lumen updates the preview whenever you save the scene or a texture. A JSON event such as `{"event":"frame","revision":1}` on stdout signals that a new frame is ready. If you receive an `error` event, check stderr. The PNG on disk may still show the previous frame. Press **Ctrl+C** to stop watching.

## Inside the example scenes

- **[Treehouse Real](examples/Treehouse-Real.lum)** uses procedural vegetation. The `check` command counts 3,769 shapes. Lumen adds leaves and grass before rendering, bringing the total to 53,377. Set `nature 0` to disable this step.
- **[Tiles](examples/Tiles.lum)** uses two texture maps for the backsplash. The [color map](examples/ceramic.png) defines the pattern, and the [roughness map](examples/roughness.png) controls how the tiles reflect light.
- **[Sculpt](examples/Sculpt.lum)** combines `brush`, `stroke`, and `curve` to build up volume. The `carve` operation cuts recesses into the form, and `softcut` trims the base.
- **[Dusk](examples/Dusk.lum)** shows a forest at twilight with dense undergrowth and light scattering through fog.

Run `.\lumen.exe mesh examples\Sculpt.lum sculpt.stl 96` to export geometry as STL. The export omits the floor, surface finishes, and generated foliage. See [API.md](API.md) for camera settings, materials, loops, and shape operations.

## Performance and limitations

```powershell
.\benchmark.ps1 -Runs 5 -Verify
.\benchmark.ps1 -Runs 5 -SceneName Dusk -Verify
```

Each timed run starts a new process, loads the scene, renders at 1920 × 1920 with 3 × 3 antialiasing, and writes a temporary PNG. After timing ends, `-Verify` compares the PNG’s SHA-256 hash with the Lumen 0.5 reference for the unmodified scene on an RTX 5060. Omit `-Verify` if you change the scene or use different hardware.

| Scene on RTX 5060 | Run 1 | Run 2 | Run 3 | Run 4 | Run 5 |
|---|---:|---:|---:|---:|---:|
| Treehouse Real | 1,602.8 ms | 660.7 ms | 651.9 ms | 617.9 ms | 636.6 ms |
| Dusk | 741.0 ms | 744.1 ms | 720.5 ms | 709.7 ms | 746.9 ms |

All ten images matched their references. Timing varies with scene complexity, driver version, system load, and disk speed. The first run can take over a second.

Lumen 0.6 builds a bounding volume hierarchy (BVH) using the surface area heuristic while CUDA initializes. It preserves the 0.5 tie-breaking order for objects at equal distances. Version 0.6 changes BVH traversal, CUDA thread block size, and register limits while keeping the same ray counts, reflections, and effects.

For simple unions, Lumen uses the BVH to skip objects outside the ray’s path. Smooth blends and subtractions require sequential evaluation of the distance field, which can slow down large sculpted scenes. The approximate lighting model uses GGX, soft shadows, up to two reflection bounces, and GPU filtering of indirect light.

## Building from source

Use a Rust toolchain that supports the 2024 edition. The `src` directory includes precompiled PTX and CUBIN files.

```powershell
cargo build --release --locked --bin lumen
cargo test --release --locked --bin lumen -- --include-ignored
```

The executable is written to `target\release\lumen.exe`. If you edit `src\trace.cl`, rebuild the GPU code in an environment with the libraries listed in [compile_gpu.rs](src/bin/compile_gpu.rs) and [link_gpu.rs](src/bin/link_gpu.rs).

```powershell
cargo run --release --bin compile_gpu
cargo run --release --bin link_gpu
cargo build --release --locked --bin lumen
```

## License

Lumen is released under the [MIT License](LICENSE). Third-party dependencies retain their [respective licenses](licenses/).
