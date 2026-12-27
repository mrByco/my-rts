# Fenyővölgy – fejlesztői átadás

**Állapot · v0.3.0 · Rust 2024 · Macroquad 0.4.16**

A játékossal magyarul dolgozz. Először olvasd el a [tervezési döntéseket](design.md). A **v0.3.0 mérföldkő** (**többfrakciós alap, Settlers IV területhatár és Őrtornyos terjeszkedés, Fegyverkovács és Kaszárnya, Kardos gyalogos és Íjász katonák, Aranyrúd harci bónusz, RTS keretes kijelölés + mozgás/támadás + leszerelés, valamint AI Ellenfél frakció keleti táborral, elfoglalható toronnyal és portyákkal**) elkészült és játszható. A következő javasolt mérföldkő a **tél/aszály évszakciklus, állítható adókulcs, mentés/betöltés, nagyobb szimmetrikus többfrakciós térképgenerátor és multiplayer** (v0.4.0).

Az átadáskor a helyi Git-tárolóban még nincs commit. A teljes munkakönyvtár tartalmazza a projektet, a forrás és a grafika is követetlen fájl. Ellenőrizd a `git status --short` kimenetét. A `git diff` önmagában nem mutatja ezeket a fájlokat. A `target/` újraépíthető.

## Megfigyelő mód

A normál kezdőállás a `World::play`, a tesztvilág a `League::new` függvényben készül. A négy- és nyolcfalvas tesztvilágban a települések egymás után kapják meg a közös terepet és a természeti erőforrásokat egy lépésre. A lépések között a térkép a `League.map` része. A régebbi, rövid idejű tesztek a `World::village` és a `World::settlement` külön kezdőállásait használják.

```bash
cargo run --release -- --observe
cargo run --release -- --observe --eight --compare
cargo test --release league::campaign -- --ignored --nocapture
```

A nyolcfalvas próba félórás békés szakasz után bekapcsolja a háborút. Negyedóránként kiírja a készleteket, az épületek számát, a termelést és a veszteségeket.

## Első futtatás

A projekt gyökeréből futtasd. A Cargo első letöltéséhez hálózat kellhet.

```bash
cargo run
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test -- --include-ignored
```

A `cargo test -- --include-ignored` a rövid próbák mellett az öt hosszú szimulációt is futtatja.

```bash
cargo test endurance -- --ignored --nocapture
```

A fejlesztő linuxos gépén az alapértelmezett EGL néha fekete képet mentett, GLX esetén pedig előfordult a `GLXBadFBConfig` hiba. Az alábbi Mesa-beállítással volt ellenőrizhető a kép. Csak az adott terminálra vonatkozik.

```bash
export RTS_GL=glx __GLX_VENDOR_LIBRARY_NAME=mesa LIBGL_ALWAYS_SOFTWARE=true
cargo run
cargo run -- --preview
cargo run -- --preview --stats
```

A grafikus előnézetek a `preview.png` vagy a `stats.png` fájlt írják. A `--preview --housing` a három telepesházat, a `--preview --stats`, `--preview --goods` és `--preview --tools` a gazdasági lapokat mutatja.

Az építkezés fázisait a `cargo run -- --preview --digging` és a `cargo run -- --preview --hammering` mutatja. A `cargo run -- --preview --hauling` a szimulációban zajló deszkaszállításról ment képet a `preview.png` fájlba. A `cargo run -- --porters` külön összehasonlító jelenetet nyit. A normál játék a `porter-matte.png` hordárképeit használja. Az eredeti karakterlap változatlan.

A hatszöges terep vetítését és a kattintás visszaszámítását a `src/projection.rs` végzi. Irányvektorhoz a `flat`, világpozícióhoz a `project`, a legközelebbi mező kiválasztásához a `sim::hex_round` használható. A normál pálya teljesen látható. A kezdő nagyítás 125%, a görgő tartománya 55–300%.

## Hol keresd a kódot?

| Fájl | Feladat |
|---|---|
| `src/audio.rs` | Eljárási hangvilág: 16 bites WAV-szintetizátor, jukebox-alapú 3 tételes lejátszási lista (3,5 mp ambient szünettel és `[N]` váltással), erdei háttérzaj, folyóközelben erősödő vízcsobogás, kamera-távolságtól függő munka- (`pickaxe`, `anvil`, `chop`, `saw`, `build`, `plant`, `farm`, `harvest`) és UI-hangeffektek, ranglépési fanfár (`fanfare`) |
| `src/music.rs` | Settlers IV-szerű, 3 tételes korai magyar eljárási soundtrack (`Völgyi tánc`, `Ácsok és fafaragók`, `Kárpáti szellő`), dob/rim/shaker, koboz/citera, tilinkó/furulya és tárogató/kürt hangszínekkel |
| `src/food.rs` | Élelmiszerkészletek elszámolása |
| `src/sim.rs` | Szimuláció, munkaelosztás, termelés, építés és harc |
| `src/housing.rs` | Kezdőfalu és egyszeri 5, 10 vagy 20 fős betelepülés |
| `src/logistics.rs` | Feladatátadás a hordárok és a szakmunkások között |
| `src/equipment.rs` | Szerszámkészletek és kovács |
| `src/economy_hud.rs` | Munka, Áruk és Eszközök lap |
| `src/main.rs` | Kamera, egér, billentyűk (`1–8`), élő nyersanyag-felsősáv, kompakt 2×4 építési rács, Települési rang jelvény és bezárható Győzelem ablak, egységes Y-mélységrendezés, épület mögötti áttetsző telepes-sziluett, teljes animációs készlet (dőlő fa, forgó vízikerék, szikrarepülés, kéményfüst, őrjárat), gyorsítótárazott minitérkép-textúra, hangvezérlés, előnézet |
| `src/ground.rs`, `src/stocks.rs` | Előre sütött terep (fűcsomók, vadvirágok, palánkos-korlátos fahíd), lerakott rönkök, deszkák, kőhalmok (`stocks::stone`) és kosarak rajzolása |
| `src/endurance.rs` | Három egyórás falupróba (`villages`), egy négyórás ipari teszt (`industry`), ellátásmérő / tartósan teli raktár próba (`supply_baseline`), és a 2 órás teljes 8-épületes gazdasági teszt (`full_economy`) mind a 4 nyersanyag (fa, kő, szerszám, étel) pontos megmaradásával |
| `assets/nature/` | Népfüggetlen pixel-art táj sprite-ok: `pine.png`, `oak.png`, `rocks.png` |
| `assets/factions/magyar/buildings/` | Korai magyar pixel-art épületek egyesével: `depot.png`, `farm.png`, `lodge.png`, `forester.png`, `mill.png`, `quarry.png`, `smith.png`, `bakery.png`, `tower.png` |
| `assets/factions/magyar/people/` | Korai magyar pixel-art telepesek egyesével: `farmer.png`, `woman.png`, `harvester.png`, `builder.png`, `forester.png`, `porter.png`, `woodcutter.png`, `sawyer.png`, `child.png` |
| `build.rs` | Linuxos ALSA linkelés a verziózott futásidejű könyvtárhoz |
| `village.ogg` | Korábbi háttérzene (már nincs aktívan betöltve; az új 3 tételes zene az `src/music.rs`-ből készül) |

## Mi készült el a v0.1.0-ben?

- **Elfogadott játékosi célok (v0.1.0):**
  - Teljes, játszható Settlers-szerű gazdaság és nyersanyagláncok kiépítése.
  - Minden hiányzó animáció pótlása és egységes, éles korai magyar pixel-art stílusvilág (`FilterMode::Nearest`).
  - Fizikai 1-esével történő anyagfelvétel építkezésnél (a rönk/deszka/kő nem lerakáskor, hanem a raktári felvételkor csökken).
- **Megvalósítás és tesztek:**
  - **4 új épület és teljes termelési lánc (`1–8`):**
    - **Kőfejtő (`5`, `quarry.png`)**: 4 rönk; sziklák bányászata (`STONE_PER_ROCK = 6`), a kimerülő szikla összezsugorodik és járható rét lesz belőle.
    - **Kovácsműhely (`6`, `smith.png`)**: 2 rönk + 2 deszka + 2 kő (beépített kezdőfelszereléssel, hogy sose alakulhasson ki szerszám-holtpont); `1 rönk + 1 kő → 2 szerszám`.
    - A pékség lisztet és vizet dolgoz fel.
    - Az őrtorony őrei lándzsát vesznek fel.
  - A kovács a hiány és a beállított prioritás szerint pótolja a 16 eszköztípust.
  - **Települési rang és győzelem (`World::rank()`):** 4 szint (`Telep → Falu → Nagyközség → Mezőváros → Váruradalom`), felső sávban élő nyersanyagkijelzővel (`Rönk`, `Deszka`, `Kő`, `Szerszám`, `Étel`, `Lakos`), ranglépési fanfárral és bezárható Győzelem képernyővel (utána szabadon tovább játszható).
  - **Teljes 4-nyersanyagos megmaradási tesztek:** `quarry_mines_stone_and_depletes_rock`, `toolsmith_forges_tools_and_equips_workplaces`, `bakery_multiplies_food_with_exact_conservation`, `multi_material_watchtower_garrison_and_rank`, valamint a 2 órás `endurance::full_economy` (144 000 tick, mind a 4 nyersanyag pontos egyenlege és önálló `Váruradalom` elérés).

## Animációs és grafikai leltár

### Kész (v0.1.0 – teljes körű)
- **Moduláris korai magyar / Kárpát-medencei pixel-art sprite-ok** (`assets/nature/` és `assets/factions/magyar/{buildings,people}/`): 9 épület, 9 karakter, 3 tájelem; valódi natív pixel-art, 1-bites alfa, kvantált színpaletta, éles 1 px kontúr, `FilterMode::Nearest`.
- Járás, ütemes billegés és sakktáblamintás talajárnyék.
- Férfi földművelés (`Job::Farm`, páros `id`): lendületes kapálás, árnyalt kapaív, felpattanó földrögök.
- Női földművelés (`Job::Farm`, páratlan `id`): hajoló kézi kapálás/vetés, mag- és földszemcsék.
- Betakarítás / adószállítás (`Job::Harvest`, `Job::Tax`): búzakéve férfi és női telepesnél is.
- Rönk-, deszka-, kő-, szerszám- és kenyércipelés (`Return`, `Build`, `MillCarry`, `Deliver`, `StoneReturn`, `SmithCarry`, `ToolDeliver`, `BakeCarry`, `BreadDeliver`).
- Favágás (`Job::Cut`) és **dőlő fa animáció** kivágáskor: fejszelendítés, suhanásív, faforgácsok, fa csillapított remegése, majd 0,75 mp-es dőlés és halványodás.
- Építés (`Job::Build`): ács-kalapálás fakalapáccsal, aranyszínű fűrészpor és 1-esével növekvő építési fázis.
- **3 fázisú faültetés (`Job::Plant`):** gödörásás ásóval és földrögökkel → csemete leengedése a gödörbe → földkupac visszatemetése és tömörítése.
- **Fűrészmalom aktív animáció (`Job::Saw`):** forgó fa vízikerék és kiszálló fűrészpor fűrészelés közben.
- **Kőfejtés (`Job::Quarry`):** csákánylendítés, repülő sziklaszilánkok, a bányászott szikla remegése és fokozatos zsugorodása.
- **Kovácsműhely (`Job::Forge`):** parázsló tűztér, ritmikus üllőkalapálás, izzó szikrák és sötét kéményfüst.
- Pékség és gabonaudvarok épületeffektjei.
- **Őrtorony őrjárat (`Job::Patrol`):** lándzsával és kerek pajzzsal járőröző őrök a torony körül.
- A telepesházak képei az `assets/factions/magyar/buildings/housing.png` fájlban vannak.
- **Felvételi animációk:** hajolás és felvillanás balta-, csemete-, deszka-, alapanyag-felvételkor (`Equip`, `Nursery`, `Collect`, `Fetch`, `MillFetch`, `SmithFetch`, `BakeFetch`).
- Épület mögötti áttetsző telepes-sziluett és talajgyűrű (`occluded_by_building`).

### Későbbi vizuális bővítések (opcionális, v0.2.0+)
- Búzamező növekedési fázisai (vetett → zöld → érett kalász) és évszakok.
- Dedikált katona/kovács/pék karakter-sprite-ok (ma a korai magyar munkás- és kézműves-sprite-ok + fegyver/szerszám rátét adja meg a szerepüket).

## Következő munka – javasolt v0.2.0

### Fejlesztői javaslatok (még nyitott, a játékossal egyeztetendő)

1. **Stabil azonosítók (`WorkerId`, `SiteId`) bevezetése** az öregedés és elhalálozás előtt, mivel a `Worker` és `Site` hivatkozások ma vektorindexek.
2. **Mentés és betöltés (JSON/bináris pillanatkép)**, valamint több térképméret / seed választó.
3. **Katonaság, ellenséges portyázók / másik nép és közvetlen csapatirányítás** (a meglévő Őrtorony-őrségre építve).
4. Opcionális helyi munkahelyi élelmiszer-tárolók.
5. **Közös perzisztens világ, AI-helytartó és törvényalkotás.**

A következő módosítás után frissítsd az állapotot, a kipróbált parancsokat és a még nyitott döntéseket. A játékos ötleteit és a fejlesztői javaslatokat tartsd külön.
