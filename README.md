# launcher-pizdos

Launcher de jocuri Windows pentru Linux. Ține o bibliotecă de jocuri cu coperți, pornește fiecare joc prin [`umu-run`](https://github.com/Open-Wine-Components/umu-launcher) cu GE-Proton, numără timpul jucat și poate instala jocuri din installere, arhive sau imagini `.iso`.

Un singur binar: fără argumente deschide fereastra (Tauri 2 + Svelte 5), cu argumente lucrează în linia de comandă. Interfața e în limba română.

Făcut și testat pe CachyOS / Arch Linux. Alte distribuții nu sunt testate.

## Ce face

- Bibliotecă în grilă sau rând, cu coperți, hero și logo de la [SteamGridDB](https://www.steamgriddb.com/) (opțional), favorite, filtre și sortare.
- Pornește și oprește jocuri; arată ce rulează; păstrează logul fiecărei sesiuni.
- Statistici: timp jucat per joc, sesiuni, hartă de activitate pe an.
- Setări per joc: exe (și exe alternative), Proton, prefix Wine, argumente, variabile de mediu, override-uri DLL, MangoHud, GameMode, PRIME (NVIDIA).
- Instalare din:
  - `setup.exe` Inno Setup / GOG: extras direct cu `innoextract`, fără Wine;
  - alt installer sau `.msi`: rulat sub Proton, apoi alegi exe-ul jocului;
  - arhive zip / 7z / rar (și pe mai multe părți), `.iso`;
  - arhive FreeArc (`.doi` / `.bin` lângă un `setup.exe`), extrase cu `unarc.dll` din setup;
  - un folder cu jocul deja instalat.
- Control cu tastatura și gamepadul; poți trage un `.exe`, un folder sau o arhivă direct pe fereastră.

Folosește-l doar cu jocuri pe care le deții.

## Cerințe

- Arch Linux sau derivate (CachyOS, EndeavourOS, Manjaro).
- Pachete (instalate automat de `makepkg -s`): `webkit2gtk-4.1`, `gtk3`, `umu-launcher`, `7zip`, `innoextract`, `curl`.
- Pentru build: `base-devel`, `cargo` (sau `rustup`), `nodejs`, `npm`, `git`.
- Un Proton în unul din folderele de mai jos. Recomandat GE-Proton, de exemplu din AUR (`proton-ge-custom-bin`) sau cu ProtonUp-Qt:
  - `~/.local/share/Steam/compatibilitytools.d`
  - `~/.steam/root/compatibilitytools.d`
  - `~/.var/app/com.valvesoftware.Steam/data/Steam/compatibilitytools.d` (Steam Flatpak)
  - `/usr/share/steam/compatibilitytools.d`

  Orice Proton din aceste foldere poate fi ales pe nume (de exemplu `proton-cachyos`). Dacă Protonul cerut de un joc lipsește, se folosește cel mai nou GE-Proton găsit.
- Opțional: `winetricks` (dependențe Windows în prefix), `mangohud`, `gamemode`.

## Instalare

```bash
git clone https://github.com/El-Petriko/launcher-pizdos.git
cd launcher-pizdos
BUILDDIR=/tmp/lpz-build makepkg -sif
```

`BUILDDIR` e obligatoriu: `PKGBUILD` construiește direct din acest checkout, iar folderul `src/` din repo e codul Rust, nu folderul de lucru al lui `makepkg`. Primul build durează câteva minute (Rust în mod release + interfața web).

Pachetul instalează `/usr/bin/launcher-pizdos`, intrarea din meniu și iconița.

Actualizare (din folderul clonat): `./update.sh` face `git pull --ff-only`, apoi reconstruiește și reinstalează.

Dezinstalare: `sudo pacman -R launcher-pizdos`. Datele tale (mai jos) rămân pe disc.

## Folosire

Deschizi „Launcher Pizdos” din meniu sau rulezi `launcher-pizdos`.

1. **Adaugă un joc**: butonul „+ Adaugă” sau tragi pe fereastră un `.exe`, un folder, un installer, o arhivă ori un `.iso`. Alegi numele, Protonul și, la instalare, folderul de destinație. Prefixul Wine al jocului se creează în `~/Games/prefixes/<slug>`.
2. **Joacă / Oprește** de pe copertă sau din bara de detaliu.
3. **Setările jocului**: ⚙ sau clic dreapta pe copertă. Tot de acolo: favorite, imagini, ultimul log, `winecfg` / `winetricks` în prefix, eliminarea jocului (alegi ce se șterge: intrarea, prefixul, folderul jocului).
4. **Coperți automate** (opțional): fă-ți un cont pe SteamGridDB, ia cheia API din Preferences → API și pune-o în `~/.config/launcher-pizdos/steamgriddb.key` (sau în variabila `SGDB_KEY`). Fără cheie, launcherul merge normal, doar fără coperți descărcate; poți pune imagini proprii.

Tastatură: săgeți, Enter, Escape. Alt+F4 sau închiderea ferestrei deschide un dialog de ieșire.

Linia de comandă:

```
launcher-pizdos list                     listează jocurile
launcher-pizdos run <slug>               pornește un joc
launcher-pizdos add <slug> <folder>      adaugă un joc deja instalat
launcher-pizdos install <slug> <sursă> <dest>
launcher-pizdos setup <slug> <setup.exe>
launcher-pizdos cover|hero <slug> <imagine>
launcher-pizdos art [slug...]            descarcă imagini de la SteamGridDB
launcher-pizdos --help
```

`slug` e numele intern al jocului: doar `a-z`, `0-9` și `-`.

## Unde stau datele

| Ce | Unde |
|---|---|
| Jocuri (un fișier TOML per joc, editabil de mână) | `~/.config/launcher-pizdos/games/<slug>.toml` |
| Coperți și imagini | `~/.config/launcher-pizdos/covers/` |
| Cheia SteamGridDB | `~/.config/launcher-pizdos/steamgriddb.key` |
| Timp jucat, sesiuni, favorite | `~/.local/state/launcher-pizdos/state.toml` (+ copia `state.toml.bak`) |
| Loguri | `~/.local/state/launcher-pizdos/logs/<slug>/` |
| Cache (căutări SteamGridDB, fundaluri) | `~/.cache/launcher-pizdos/` |
| Prefixe Wine create de launcher | `~/Games/prefixes/` |

Folderele de config și stare se pot muta cu `LPZ_CONFIG_DIR` și `LPZ_STATE_DIR`.

## Depanare

- **„niciun GE-Proton instalat”**: instalează un Proton într-unul din folderele de la Cerințe; contează doar folderele care conțin fișierul `proton`.
- **„umu-run lipsește”**: `sudo pacman -S umu-launcher`.
- **Jocul nu pornește sau se închide imediat**: deschide „Ultimul log” din meniul jocului sau citește `~/.local/state/launcher-pizdos/logs/<slug>/`. Încearcă alt Proton din setările jocului.
- **Laptop cu placă NVIDIA**: opțiunea PRIME (implicit pornită) rulează jocul pe placa dedicată. Se aplică doar când driverul NVIDIA e încărcat.
- **`state.toml` corupt**: launcherul îl redenumește în `state.toml.corrupt-<timp>` și recuperează din `state.toml.bak` (pot lipsi ultimele sesiuni).
- **Un TOML de joc stricat** apare ca problemă în fereastră; îl repari de mână sau îl ștergi.
- **Fereastra goală sau neagră** (unele plăci NVIDIA cu WebKitGTK): pornește cu `WEBKIT_DISABLE_DMABUF_RENDERER=1 launcher-pizdos`.

## Dezvoltare

```bash
cargo build --release          # construiește și interfața (npm ci + vite build)
cargo test
npm --prefix ui test
./smoke.sh                     # rulează `list` pe date false într-un HOME temporar
LPZ_CONFIG_DIR=/tmp/lpz/c LPZ_STATE_DIR=/tmp/lpz/s sh dummy-data.sh   # date false pentru UI (cere ImageMagick)
```

`unpack/unpack.exe` e un wrapper Windows de 32 de biți peste `unarc.dll`, folosit la extragerea arhivelor FreeArc; sursa e în `unpack/unpack.c`, iar `k32/u32 .def/.lib` sunt bibliotecile de import cu care a fost legat.

Istoricul versiunilor: [CHANGELOG.md](CHANGELOG.md).

## Licență

[GPL-3.0-or-later](LICENSE).
