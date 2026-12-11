# Istoric versiuni

## Nelansat
- Logo-urile au aceeași greutate vizuală: mărime după arie, marginile transparente decupate la salvare.
- Mărime logo pe joc (S / M / L / XL), aleasă cu preview în „Alege logo”.
- „Desenează…” la logo: pensulă, radieră, culoare, mărime, anulare; desenul se salvează ca logo.

## 1.0
- Instalare reproductibilă: `PKGBUILD` (dependențele declarate, `.desktop` și iconiță instalate ca fișiere), `update.sh`, `smoke.sh`.
- `launcher-pizdos --help` / `--version`; slug-urile din CLI sunt validate.
- README și acest istoric.
- `cargo clippy` fără warnings.

## beta 3.3
- Antetul încape pe un rând: sortarea și filtrele stau în meniul „Filtre”.
- Grila are bară de detaliu cu Joacă; butoane unificate, focus vizibil, stare goală cu indiciu de drag & drop.

## beta 3.2
- Instalarea se poate anula și arată progres.
- Ștergere sigură a jocurilor; curățare mai atentă.

## beta 3.1
- Date protejate: starea se salvează cu copie `.bak`, fișierul corupt e păstrat și recuperat.
- GE-Proton găsit în toate locurile uzuale.
- Erorile apar în fereastră.

## beta 3.0
- Aspect nou, în stil consolă.
- Titlul peste care ții cursorul derulează până la capăt în WebKitGTK.

## beta 2.4
- Instalare directă din installere Inno/GOG, fără Wine.
- Arhive pe mai multe părți și ISO.
- Wine din GE-Proton pentru repack-urile DODI.

## beta 2.3
- Logo, exe-uri alternative, titluri pe un rând, sunete.
- La ștergere alegi folderul jocului și vezi ce șterge fiecare bifă.

## beta 2.2
- Jocurile care rulează apar în bibliotecă, nu pe tot ecranul.
- Jocurile pornite sunt preluate după repornirea launcherului.

## beta 2.1
- Butoane native de răsfoire.
- Alegător de coperți SteamGridDB cu previzualizare.
- Imaginea hero e micșorată la import.

## beta 2.0
- Fără scurtături cu litere: butoane pe copertă, meniu contextual, drag and drop.
- Eliminarea jocurilor din launcher.

## beta 1.1
- Buton de oprire, recuperare de sesiune după repornire.
- MangoHud și GameMode, unelte de prefix, coada logului.
- Statistici pe an, gamepad, intrare `.desktop`.

## beta 1.0
- Trecere pe Tauri: fereastră Svelte în loc de TUI (TUI, Ghostty și KWin scoase).
- Instalare, setări joc și SteamGridDB din fereastră.

## alpha 2.5
- Dialog de ieșire (KWin). Ultima versiune cu TUI.
- Script cu date false pentru test.

## alpha 2.4
- Setări joc, favorite, sortare, statistici de timp jucat.
- Installerele FitGirl/Inno pe părți sunt recunoscute ca setup, nu DODI.
- Meniu rotunjit, panou de ajutor; grila scoasă.

## alpha 2.3
- Installer universal sub Proton, adăugare joc deja instalat, editare intrare.

## alpha 2.2
- Coperți de la SteamGridDB.

## alpha 2.1
- Aspect de consolă, fundaluri hero, randare în fundal.

## alpha 2.0
- Redenumit `launcher-pizdos`, TUI refăcut.

## alpha 1.0
- Primul launcher: TUI Oțel și instalare repack.
