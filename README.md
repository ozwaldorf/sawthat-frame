<div align="center">
  <img src="site/logo.svg" width="112" alt="SawThat Frame logo" />
  <h1>SawThat Frame</h1>
  <p>
    E-paper frame showing album art for the concerts you have logged on
    <a href="https://sawthat.band">sawthat.band</a>, running on the
    <a href="https://www.waveshare.com/esp32-s3-photopainter.htm">Waveshare ESP32-S3-PhotoPainter</a>.
  </p>
</div>

## Preview Gallery

<table>
  <tr>
    <td><img height="300" alt="Frame in landscape" src="docs/photos/frame_horiz.webp" /></td>
    <td><img height="300" alt="Frame in portrait" src="docs/photos/frame_vert.webp" /></td>
  </tr>
</table>

<table>
  <tr>
    <td><img width="150" alt="Santana" src="docs/examples/santana_2012_horiz.png" /></td>
    <td><img width="150" alt="Primus" src="docs/examples/primus_2014_horiz.png" /></td>
    <td><img width="150" alt="Billy Strings" src="docs/examples/billy_strings_2017_horiz.png" /></td>
    <td><img width="150" alt="Korn" src="docs/examples/korn_2022_horiz.png" /></td>
  </tr>
  <tr>
    <td><img width="150" alt="GRiZ" src="docs/examples/griz_2022_horiz.png" /></td>
    <td><img width="150" alt="Yonder Mountain" src="docs/examples/yonder_mountain_2024_horiz.png" /></td>
    <td><img width="150" alt="Atmosphere" src="docs/examples/atmosphere_2025_horiz.png" /></td>
    <td><img width="150" alt="Phish" src="docs/examples/phish_2025_horiz.png" /></td>
  </tr>
</table>

## Installation

1. Insert a FAT32 SD card (cards up to 32GB usually are).
2. Plug the frame into a computer over USB-C and open <https://sawthat-frame.ossian.dev/>
   in Chrome or Edge. If the frame's serial port is not listed, press KEY to wake the frame; it
   has no reset button.
3. Optionally enter your WiFi, SawThat user and a font, then press Connect. The page reads the
   firmware version the frame starts:
   - Missing, out of date or not this firmware: the frame is erased and the latest firmware is
     written, with the settings if any were entered.
   - Already the latest: only the settings are written, and the firmware is left alone.

   Without settings the SD card is not touched, so a card that is already set up keeps its
   `CONFIG.TXT`. Without one the frame shows the [demo screen](#demo-screen), for setting it up
   later or giving it away.
4. Wait for the first sync.

Settings and the font are written to flash, applied to `CONFIG.TXT` and the SD card the next time
the frame starts, then erased from flash. Other keys in `CONFIG.TXT` are kept. The frame then
syncs; after a change of user, the previous user's artwork is removed.

Alternatively, fill in [`docs/CONFIG.TXT`](docs/CONFIG.TXT) on the card, or boot with a blank card
and edit the generated template over [USB](#usb-drive-mode).

### Demo Screen

A frame with an SD card but no `WIFI_SSID` or `SAWTHAT_USER_ID` shows instructions for setting it
up from the web installer, beside a few example posters. It does not use WiFi. Connected to a computer it
stays awake for a minute after a wake so the installer can reach it; press KEY to wake it
again. Hold KEY to rotate the screen, or tap BOOT to edit `CONFIG.TXT` in
[USB drive mode](#usb-drive-mode).

`DEMO_MESSAGE` replaces the title on that screen with a message of your own, for a frame given
as a gift. It is shown as large as fits above the steps and cut with an ellipsis beyond that.
Characters the built-in font lacks are shown as `?`.

## Configuration

`CONFIG.TXT` in the SD card root, read at every boot. Lines are `KEY=VALUE`; `#` starts a comment.

| Key | Default | Purpose |
|-----|---------|---------|
| `WIFI_SSID` | required | WiFi network, on 2.4 GHz (the frame has no 5 GHz radio) |
| `WIFI_PASS` | open network | WiFi password |
| `SAWTHAT_USER_ID` | required | SawThat username (the name in `name.sawthat.band`), user ID or profile URL |
| `REFRESH_MINUTES` | 15 | Minutes between artwork changes (1-1440) |
| `ORIENTATION` | vertical | `horizontal` or `vertical` |
| `DEMO_MESSAGE` | none | Message on the [demo screen](#demo-screen); `\n` breaks the line, `\\` is a backslash, at most 200 characters |

Put `FONT.TTF` or `FONT.OTF` in the card root to replace the built-in font (IBM Plex Mono Bold);
changing it re-renders all artwork.

An invalid config, an unusable SD card or a failed WiFi connection shows a setup screen with the
problem; a config without WiFi or a user shows the [demo screen](#demo-screen). WiFi failures
retry every `REFRESH_MINUTES`.

### USB Drive Mode

Connected to a computer, the frame exposes the whole SD card as a USB drive from the setup
screen, or at any time by pressing BOOT (also on the demo screen). Eject it when done and the frame restarts with the new
config. The serial console is unavailable while the drive is shown.

## Controls

| Input | Effect |
|-------|--------|
| Tap KEY | Next item |
| Hold KEY | Toggle orientation |
| Tap BOOT | Toggle USB drive mode (connected to a computer) |
| Hold BOOT | Check for a firmware update and install it, then sync concerts |

Do not hold BOOT while the frame powers on: that enters ESP32 download mode.

### Firmware Updates

Each sync checks for a newer release and shows a notice in the top-right corner when there is
one. Holding BOOT downloads it over WiFi, checks its signature, writes it to the spare app slot and
restarts into it. An update that crashes, or restarts three times before refreshing the screen,
switches back to the previous firmware.

The green LED flashes once for a press and three times for a rotation. The red LED is solid when
idle, blinks while syncing and blinks fast while connecting to WiFi. Both flash together while a
firmware update installs.

On a crash the frame shows the panic and stack trace with a QR code for a pre-filled GitHub
issue, then turns off until KEY is pressed.

## Sync

A sync fetches concerts and renders missing artwork for the current orientation. It runs on
power-on, on a BOOT hold, after every item has been shown once, and on switching to an
orientation with no artwork. Other wakes only read from the SD card. If SawThat is unreachable,
the last response is used.

```
/CONFIG.TXT           # Configuration
/FONT.TTF             # Optional font (or FONT.OTF)
/BATTERY.CSV          # Power reading per wake
/concerts/
  BANDS.JSN           # Last SawThat response
  HORIZ.JSN           # Concerts with horizontal artwork
  VERT.JSN            # Concerts with vertical artwork
  horiz/{hash}.IMG    # 400x480 artwork
  vert/{hash}.IMG     # 480x800 artwork
```

Images are a 4-byte size header followed by 4-bit palette indices, named by a hash of the
concert and font. Stale images are removed after each sync.

## Specifications

### Firmware Lifecycle

```mermaid
stateDiagram-v2
    PowerOn --> Boot
    Wake --> Boot: Refresh timer or button

    state Boot {
        direction LR
        InitSD: Init SD card
        InitSD --> LoadConfig: Read CONFIG.TXT
        LoadConfig --> LoadList: Load concert list for orientation
    }

    Boot --> Setup: Invalid config
    Boot --> Demo: No WiFi or user set
    Demo --> UsbDrive: BOOT tap, computer connected
    Demo --> Wake: Sleep until button or USB plug
    Setup --> UsbDrive: Computer connected
    UsbDrive --> PowerOn: Eject, unplug, or button
    Setup --> Wake: Sleep until button, USB plug,\nor retry timer (WiFi failure)
    Boot --> NeedSync

    state NeedSync <<choice>>
    NeedSync --> Sync: Power-on, cycle complete,\nor no artwork
    NeedSync --> Display: Otherwise

    state Sync {
        direction LR
        [*] --> Fetch: Fetch concerts
        Fetch --> Show: Show screen + dialog
        Show --> Render: Render missing artwork
        Render --> Erase: Erase dialog
    }

    state Display {
        direction LR
        [*] --> Read: Read artwork from SD
        Read --> Refresh: E-paper refresh
    }

    Sync --> Setup: WiFi failed
    Sync --> Input
    Display --> Input

    state Input <<choice>>
    Input --> NeedSync: Button tap
    Input --> Orientation: Button hold
    Input --> Sleep: No input

    Orientation --> NeedSync: Toggle horiz/vert
```

### Network Interactions

```mermaid
sequenceDiagram
    participant FW as Firmware
    participant ST as SawThat.band
    participant DZ as Deezer

    FW->>ST: GET /api/bands?id={user_id}
    ST-->>FW: Bands and concerts JSON
    Note over FW: Store response, compute concert list

    loop Each concert without artwork
        FW->>DZ: GET /search/artist?q={band}
        DZ-->>FW: Artist ID
        FW->>DZ: GET /artist/{id}/albums
        DZ-->>FW: Albums with release dates
        FW->>DZ: GET cover (closest album before the concert, sized for the layout)
        DZ-->>FW: Album art JPEG
        Note over FW: Render and store to SD
    end
```

Albums are looked up once per band per sync. If no album precedes the concert, the band's
Spotify picture from SawThat is used instead.

### Image Processing Pipeline

The `render` crate (`no_std`) transforms source images for the 6-color display:

1. **Resize**: Cover-fit with center crop (400x360 horizontal, 480x680 vertical). Deezer covers
   are requested at the covering size so only a crop is needed
2. **Tone adjustments**: Exposure (x0.8), saturation boost (x2.0), and S-curve for mid-tones
3. **Background color**: Dominant color of the bottom 10% of the adjusted image
4. **Canvas composition**: Image area with gradient blend into solid background for text
5. **Dithering**: Floyd-Steinberg error diffusion in OKLab color space to the 6-color palette
6. **Text rendering**: Concert info (band, date, venue) with adaptive font sizing

The same pipeline can be run on a host to preview output:

```bash
cd crates/render
cargo run --release --example render -- cover.jpg "Band" 27-07-2012 "Venue" out
```

The `screens` example builds the firmware's screen drawing for the host and writes the demo
screen as `out_demo_horiz.png` and `out_demo_vert.png`:

```bash
cargo run --release --example screens -- out
```

The posters on the demo screen are rendered like the artwork, at a third of its size, and
bundled with the firmware. To regenerate them, put the album cover of each
concert in a directory as `santana_2012.jpg` and so on (the names are in the example), then:

```bash
cargo run --release --example posters -- <covers> ../firmware/assets/posters
```


## Development

Requires rustup, espup and espflash (`nix develop` provides them). The toolchain is pinned, as
esp-hal 1.2.2 does not link with 1.99:

```bash
espup install -t esp32s3 -v 1.98.1.0
source ~/export-esp.sh
```

Build, flash and open the serial console:

```bash
cd crates/firmware
cargo run --release
```

The runner embeds function names (`crates/symtab`) so crash reports show a named stack trace.

Publishing a GitHub release attaches the firmware to it, signs the app image for updates over
WiFi and deploys the web installer. Signing uses the `OTA_SIGNING_KEY` secret (an Ed25519 PEM key)
of the `release` environment, which only `v*` tags can use; its public key is `PUBLIC_KEY` in
`crates/firmware/src/ota.rs`. The flash layout is `crates/firmware/partitions.csv`.

### Maintenance

- `embassy-net` is pinned exactly: `alloc_tcp_state` in `crates/firmware/src/bin/main.rs`
  assumes a zeroed `TcpClientState` equals `TcpClientState::new()`. Re-check before upgrading.
- The main core needs over 75KB of stack. Keep large buffers out of internal RAM.
