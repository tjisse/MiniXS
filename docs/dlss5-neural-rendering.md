# DLSS 5 Neural Rendering with MiniXS

This MiniXS port adds an optional Neural Rendering pass before or after AMD FSR upscaling. The pass is off by default and uses the external [DLSS 5 NR runtime 1.4.1](https://github.com/RedDukeDev/dlss5-nr-amd-custom/releases/tag/1.4.1).

## Prerequisites

- A MiniXS build with its normal D3D12 Agility SDK and AMD FSR runtime/provider installed. For a source build, install Rust as pinned by `rust-toolchain.toml`, Visual Studio C++ Build Tools and the Windows SDK, plus DirectX Shader Compiler (`dxc.exe`). Set `DXC` to the compiler path before `cargo build --release --locked --bin MiniXS`; see the build section in the [README](../README.md).
- The HIP SDK version required by the external NR runtime.
- The complete RedDukeDev 1.4.1 runtime package. Copy its entire `OptiScaler/dlss5nr` folder beside `MiniXS.exe` as `dlss5nr`. Keep `dlss5nr_runtime.dll`, `nvngx_dlssnr.dll`, `kernels/`, `zluda/`, and the rest of the package together. Alternatively, set `LARP_DLSS5_DIR` to the complete folder; the executable also searches `OptiScaler/dlss5nr` beside itself.

Install the AMD FidelityFX SDK 2.4.0 DX12 DLLs using `MiniXS.exe get-fsr`. Install the Neural Rendering runtime from RedDukeDev separately, using the folder layout above.

## Run from the CLI

Select AMD FSR and enable Neural Rendering through `MiniXS.exe play --set`. The two commands below compare FSR alone with FSR plus Neural Rendering at 25% scale, before FSR, in async mode with preset 2. Both run with frame generation off.

```powershell
# FSR baseline
.\MiniXS.exe play "<title_dir>\<title_exe>" --res 2560x1440 --framegen off `
  --set LARP_UPSCALER=fsr --set LARP_DLSS5=0

# FSR with Neural Rendering
.\MiniXS.exe play "<title_dir>\<title_exe>" --res 2560x1440 --framegen off `
  --set LARP_UPSCALER=fsr --set LARP_DLSS5=0.25 `
  --set LARP_DLSS5_STAGE=pre --set LARP_DLSS5_MODE=async --set LARP_DLSS5_PRESET=2
```

For a matched comparison, warm both builds' shader caches and use the same scene in SDR. Match the console profile, output resolution, FSR provider version and quality, and frame cap. Compare median and p95 frame times after the first NR result. See the [CNF-KittyGasm setup](https://github.com/tjisse/CNF-KittyGasm/blob/feature/optional-dlss5-nr-1.4.1/docs/dlss5-neural-rendering.md) and [VIctory Bogdy setup](https://github.com/tjisse/victory-bogdy/blob/feature/optional-dlss5-nr-1.4.1/docs/dlss5-neural-rendering.md) for the corresponding switches.

## Confirm the runtime ran

`MiniXS.exe play` prints the path to its `minixs-play-*.log` session log, normally under `%LOCALAPPDATA%\victory\logs`. Check that log for:

- `DLSS 5 NR: configured; waiting for a compatible FSR dispatch` — the setting was read.
- `DLSS 5 NR: runtime started` — the external library loaded and its context was created.
- `DLSS 5 NR: network running` and `DLSS 5 NR: first result` — inference produced output.
- The FSR upscaler/provider startup messages — confirm the same provider is active in baseline and test runs.

If the log stops at configuration, check for runtime-load, adapter-verification, or unsupported-input warnings. The runtime binds to the D3D12 adapter MiniXS uses. When setting `LARP_ADAPTER`, ensure the HIP runtime can see that same GPU.

## Settings

| Setting | Environment variable | Values |
| --- | --- | --- |
| Network resolution | `LARP_DLSS5` | `0` off (default), `0.25`–`1.0` |
| Before/after FSR | `LARP_DLSS5_STAGE` | `pre` (default), `post` where the FSR output format supports it |
| Execution mode | `LARP_DLSS5_MODE` | `async` (default), `sync` |
| Network preset | `LARP_DLSS5_PRESET` | `0` library default, `1` preset 1 (larger), `2` preset 2 (smaller/faster) |
| Style | `LARP_DLSS5_STYLE` | `0` default, `1` natural, `2` cinematic |
| Intensity | `LARP_DLSS5_INTENSITY` | `0`–`1`, default `1` |
| Local tone | `LARP_DLSS5_LOCAL_TONE` | `0`–`2`, default `1` |
| Local structure | `LARP_DLSS5_LOCAL_STRUCTURE` | `0`–`2`, default `1` |
| Skin structure | `LARP_DLSS5_SKIN_STRUCTURE` | `auto` (default), or `0`–`2` |
| Passes | `LARP_DLSS5_PASSES` | `1`–`8`, default `1` |
| Keep local tone | `LARP_DLSS5_KEEP_LOCAL_TONE` | `1` (default), `0` |
| Detail | `LARP_DLSS5_STRENGTH` | `0`–`2`, default `1` |
| Colour | `LARP_DLSS5_COLOUR_STRENGTH` | `0`–`4`, default `1` |
| Max ratio | `LARP_DLSS5_MAX_RATIO` | `1`–`8`, default `2` |
| Blend frames | `LARP_DLSS5_BLEND_FRAMES` | `0`–`8`, default `4` |
| Follow motion | `LARP_DLSS5_FOLLOW_MOTION` | `1` (default), `0` |
| Network history | `LARP_DLSS5_HISTORY` | `0` (default), `1` |
| Max age | `LARP_DLSS5_MAX_AGE` | `1`–`60` frames, default `8` |
| Show tracking | `LARP_DLSS5_SHOW_TRACKING` | `0` (default), `1` |
| Input encoding | `LARP_DLSS5_INPUT` | `auto`, `linear`, `display` |
| Exposure source | `LARP_DLSS5_EXPOSURE_MODE` | `auto`, `game`, `fixed` |
| Exposure scale | `LARP_DLSS5_EXPOSURE` | `0.05`–`20`, default `1` |
| Runtime directory | `LARP_DLSS5_DIR` | Path to the complete external runtime folder |

Async overlaps inference with later frames and reprojects prior results with motion vectors. Sync uses same-frame results and can reduce trailing at the cost of longer frames. Temporal controls such as Blend frames, Follow motion, Network history, Max age and Show tracking apply to asynchronous processing.

## Provenance and license

The MiniXS integration is distributed under GPL-3.0-or-later and adapted from [`larp-amd` commit `1853c86`](https://github.com/tjisse/larp-amd/commit/1853c861ad45ed41b82dd3f99bc6d420da1c2c5d). RedDukeDev supplies the external runtime under its own license. [DLSS 5 NR 1.4.1 release](https://github.com/RedDukeDev/dlss5-nr-amd-custom/releases/tag/1.4.1)
