# Fenyővölgy – játékterv

**Állapot · v0.3.0**  
A [fejlesztői átadás](agents.md) tartalmazza a futtatást, a teszteket és a következő feladatokat. Az itt megadott működő számértékek a prototípus paraméterei, később hangolhatók.

## AI-falvak megfigyelése

Az **AI F9** gomb és az **F9** átvált a különálló, 256 × 256 mezős tesztvilágra. A háttérben lévő világ áll. A visszaváltás mindkét állapotot megőrzi a program bezárásáig. A tesztvilág négy településsel indul. Nyolc faluhoz használd a `cargo run --release -- --observe --eight` parancsot.

| Művelet | Kezelés |
|---|---|
| Falu kiválasztása és kamera középre állítása | 1–4 vagy 1–8, illetve a falu sora |
| Kamera és közelítés | WASD, nyilak, jobb vagy középső egérgombbal húzás, minitérkép, görgő |
| Munkás, épület vagy halom adatlapja | Bal kattintás |
| Szünet és folytatás | Szóköz |
| 1×, 2×, 5×, 10× és 50× célsebesség | Tab vagy az alsó gombok |
| Készletek, termelés és katonák összevetése | C |
| Háború be- és kikapcsolása | P |
| Visszatérés | F9 vagy Esc |

A falvak ugyanabból az erdőből, kőből és érckészletből gazdálkodnak. A saját központjuk 15 mezős körzetében építkeznek. Átfedéskor a közelebbi központ kapja a telket. A települések ötmásodpercenként vizsgálják meg, mit tudnak építeni. Ha két percig nincs mérhető gazdasági változás, vagy a folyamatban lévő építkezések együttes haladása áll, figyelmeztetés jelenik meg. A megtelt raktár is adhat ilyen jelzést.

A teszt békében indul. Háborúban a kaszárnyában kiképzett katonák a legközelebbi ellenfél központját támadják. A háború kikapcsolásakor a katonák mozgása és a harc leáll, a gazdaság működik tovább. A kétjátékos harci szabályok közül az őrtorony elfoglalása és az aranybónusz a normál játékban érhető el.

## Munkaidők

A földmunka egy emberrel 20–60 másodperc a telek lejtésétől és az épület méretétől függően. Az építés 30–120 másodperc. Minden jelen lévő munkás hozzáad a közös teljesítményhez. Az út és a szállítás ideje külön számít. A fakivágás 10, a kőfejtés és fűrészelés 12, a sütés 15, a kovácsolás 16 másodperc. Az ültetett fa három perc alatt nő meg.

## Gazdaság és irányítás

Az **I** megnyitja a gazdaságot. A **Munka** lapon az ásósok és a kalapácsosok száma külön állítható a **−5, −1, +1, +5** gombokkal. Az első szám a már felszerelt embereket mutatja, a másodikba a szerszámért tartó hordárok is beleszámítanak. A játék kezdetén szakmánként öt szerszám van a raktárban és egy a földön.

Induláskor két hordár ásóért, kettő kalapácsért indul. A munkaerőt az építési menü alatti gombokkal is állíthatod. Növeléskor annyian indulnak el, ahány szabad hordár és szerszám van. Csökkentéskor előbb a függő felvételek szűnnek meg, majd a várakozók, végül a dolgozók dobják le a szerszámot és válnak hordárrá. A munkások először megoszlanak az azonos prioritású telkek között. Aki ugyanazon a telken dolgozik, a közös munkához járul hozzá.

Az Áruk lapon választhatsz kiemelt árut. Az Adatok lapon öt perc készletváltozását látod, és a gabona elosztását is módosíthatod. Ha elfogynak a hordárok, a szállítás leállhat. A kis, közepes és nagy telepesház egyszer ad 5, 10 vagy 20 új hordárt.

| Billentyű | Művelet |
|---|---|
| U | A kijelölt épület leállítása vagy újraindítása |
| B | Az épület elsőbbségének váltása |
| T | Munkaterület kijelölése a kurzornál az ezt támogató munkahelyeken |
| L | A kis raktár áruszűrőjének váltása |
| Delete | Leállított, üres, szabad épület bontása az őrtorony kivételével |
| G | Áldás aktiválása három hitpontért |

A határőrházból induló határjáró a kijelölt pontig gyalogol. A vadászház erdő közelében termel húst. A vásártér kenyeret cserél aranyra, a révkikötő deszkát vasra. A szentély gabonából hitet termel, az ispotály hallal gyógyítja a sebesülteket.

## 1. Játékélmény és elfogadott irány

Gyors tempójú, izometrikus RTS. A játékos épületeket helyez el, termelési láncokat szervez, felderít, terjeszkedik és közvetlenül vezeti a hadseregét. A telepesek automatikusan vállalnak munkát. A mélyebb gazdaság akkor hasznos, ha döntést ad a játékosnak, például hol legyen a raktár, érdemes-e újabb szakembert kivonni az élelmiszer-termelésből, vagy megéri-e életben tartani egy hosszú utánpótlási útvonalat.

A Settlers IV a nyüzsgő falvak, a látható áruszállítás és az oldalsó kezelőfelület hangulati referenciája. A játék saját grafikát, zenét és szabályokat használ. A fontos állapotokat a térképről is le lehessen olvasni. A dinamikus árnyék, szél és évszakok kívül esnek a jelenlegi prototípuson.

### A játékos és a lakosság hatásköre

- A játékos választja ki, mit és hová épít. Az elkészült telepesház egyszeri hullámban ad új lakosokat.
- Az új telepes hordár. Az elkészült munkahely automatikusan lefoglalja a szükséges szerszámot. A hordár a felvétel helyén válik állandó szakemberré. Az utolsó hordár is válthat szakmát. A torony két őrt kér.
- A hagyományos RTS-kezelés önmagában teljes játékélményt adjon. A programozható szabályok és az LLM később további irányítási lehetőséget adnak.

## 2. Mi játszható most?

Helyi, egyszemélyes, folyamatosan futó faluszimuláció. A térkép 65 × 65 mezős, determinisztikusan előállított. A kamera izometrikus, a terepen füves részek, utak, sziklák, erdők és átkelőkkel tagolt folyó vannak. A munkások rácson keresnek útvonalat. A víz és a szikla akadály, az épületek és fák még nem teljes értékű ütközési testek. A munkások járási sebessége 1,8 mező szimulációs másodpercenként.

### Kezdés és az első döntés

A falu közös raktárral, őrtoronnyal és 36 telepessel indul. A farmokat a játékos építi meg. A kezdőkészlet 32 rönk, 8 deszka, 8 kő, 8 gabona, 6 kenyér, 4 hal, 4 vasrúd és 4 szén. A déli tisztás halmaiban 16 rönk, az összes kezdő deszka és kő, valamint többféle szerszám vár felvételre. Ezek már benne vannak az összesített készletben.

A kis ház rögtön felépíthető a kezdőkészletből. A nagyobb házakhoz deszka és kő is kell.

### Hely és készlet

| Épület | Építési költség | Működés | Jelenlegi korlát |
|---|---|---|---|
| Raktár | — | Közös állami készlet, a beszállított áru érkezéskor kerül bele | Külön 64 rönk/deszka/kő/szerszám, 128 élelem |
| Gabonafarm (`1`) | 4 rönk | Szántó és aratás | Kasza szükséges |
| Favágóház (`2`) | 4 rönk | Egy favágóhely, balta felvétele, kivágás és hazaszállítás | Egy aktív favágó házanként |
| Erdészház (`3`) | 4 rönk | Az erdész (1 szerszám) csemetét vesz fel és elülteti a közelben | A fa 180 másodperc alatt nő meg |
| Fűrészmalom (`4`) | 4 rönk | 1 rönk → 2 deszka (1 szerszám), feldolgozás 12 másodperc | 8 kész deszka, fuvaronként 2 |
| Kőfejtő (`5`) | 4 rönk | Sziklabányászat (1 szerszám), 1 kő/forduló | Sziklánként 6 kő, kimerüléskor járható rét lesz |
| Kovácsműhely (`6`) | 2 rönk + 2 deszka + 2 kő | 1 vasrúd + 1 szén → 2 szerszám (beépített kezdőfelszereléssel) | 16 mp kovácsolás |
| Pékség (`7`) | 2 rönk + 2 deszka + 2 kő | Lisztből és vízből kenyér | Sütőlapát szükséges |
| Őrtorony (`8`) | 2 deszka + 4 kő | Legfeljebb 2 őr | Őrönként egy lándzsa |

A szabad hordárok kapják először a munkát. A hordár fordulónként egy építőanyagot visz a halomról vagy a raktárból a telekre, a készlet felvételkor csökken. Közben egy hordár felveszi az ásót, majd előkészíti a telket. A kalapácsos akkor kezdheti az építést, ha a földmunka elkészült és az összes anyag megérkezett. A két szakma megtartja a szerszámát és közvetlenül a következő telekre megy. A részben elkészült földmunka és építés akkor is megmarad, ha mindenkit visszahívsz. A raktár 16 deszkáért bővíthető. Minden szint további 32 rönknek/deszkának/kőnek/szerszámnak és 64 ételnek ad helyet.

### Szállítás és a keleti település

A műhelyek raktári foglalása megakadályozza, hogy két hordár ugyanazt az árut kapja. A raktárkészlet a tényleges felvételkor csökken. A helyben lévő hozzávaló a műhelyben várja a többit. A vásártér aranyát és a kikötő vasát hordár viszi el. A kaszárnyába előbb fegyvert és élelmet szállítanak, majd az újonc is odagyalogol.

A keleti vár saját települést működtet. Négy játék-másodpercenként ellenőrzi a munkaerőt, az építési költségeket és a szabad helyeket. Egyszerre legfeljebb három építkezést indít. A keleti nyersanyagkészleteket külön kezeli a szimuláció. A támadásokhoz a helyi kaszárnyából érkezik az utánpótlás.

### Települési rangok és győzelem

A falu fejlődését 4 lépcsős rangrendszer kíséri:
- **Telep (0)** → **Falu (1)**: Favágóház + Fűrészmalom
- **Falu (1)** → **Nagyközség (2)**: Kőfejtő + Kovácsműhely
- **Nagyközség (2)** → **Mezőváros (3)**: Pékség + legalább 1 Raktárbővítés + 12 lakos
- **Mezőváros (3)** → **Váruradalom (4 – Győzelem)**: Őrtorony (1+ őr) + 16 lakos (a győzelmi ablak bezárható, a falu szabadon tovább építhető).

A térképi rakások a tényleges mennyiséghez igazodnak, nagy készletnél összevont jelzésként működnek. A pontos érték az épület adatlapján látható. A szállításra lefoglalt célhely és a már beérkezett áru külön állapot. A feldolgozás, fogyasztás, építés és bővítés költségeivel mindig el kell tudni számolni.

## 3. Telepesházak

| Alap menü | Ház | Rönk | Deszka | Kő | Új hordár |
|---|---|---:|---:|---:|---:|
| 5 | Kis | 4 | 0 | 0 | 5 |
| 6 | Közepes | 2 | 4 | 4 | 10 |
| 7 | Nagy | 4 | 8 | 6 | 20 |

Az átadás után házanként másodpercenként egy telepes lép ki. A keret egyszer használható fel. A ház kijelölve mutatja a már megérkezetteket, a bal alsó sáv összesíti a még várható érkezőket.

## 4. Munka és ellátás

A hordár felveszi és leszállítja az alapanyagot. A műhely saját szakembere dolgozza fel az alapanyagot. A kész termékért hordár érkezik. A foglalkozás és a munkahely várakozás és mozgás közben is megmarad. Az új gabonafarmon a kaszát felvevő telepes állandó földműves lesz. Mindig a saját földjén arat, a gabonát hordár viszi a malomba vagy a raktárba. A civilek nem fogyasztanak ételt. A bányákban a kedvelt étel három műszakot fedez, a többi egyet.

A munkahelyek konkrét eszközt igényelnek. A favágó baltát, a fűrészmester fűrészt, a bányász és a kőfejtő csákányt használ. Az Eszközök lapon beállítható a kovács következő gyártási prioritása.

## 5. Kezelés

| Művelet | Irányítás |
|---|---|
| Kamera, zoom | WASD, középső egérgombbal húzás, minitérkép, görgő |
| Kijelölés, épület elhelyezése | Bal kattintás |
| Ideiglenes mozgási parancs, lerakás megszakítása | Jobb kattintás |
| Épületek az aktuális kategóriában | 1–8 vagy a minitérkép alatti gombok |
| Gazdaság (Munka, Áruk, Eszközök) | I |
| Szünet, normál vagy háromszoros tempó | Szóköz, Tab |
| Zene | M és a felső sáv hangerőgombjai; N következő zeneszám |
| Kijelölés törlése, teljes újrakezdés | Esc, R |

A felület magyar. Bal oldalt a minitérkép, az építés, a statisztika és a kijelölt objektum adatai vannak. A felső sáv maradjon keskeny, és jelenleg az aktuális zeneszám címét is mutatja. A hangvilágot Settlers IV-szerű, **3 tételes korai magyar soundtrack** (`Völgyi tánc`, `Ácsok és fafaragók`, `Kárpáti szellő`, tételek között 3,5 mp ambient szünettel, `N` gombbal váltható), erdei környezeti hang, folyóközelben erősödő vízcsobogás, valamint kamera-távolságtól függő munka- és kezelőfelületi hangeffektek alkotják (`M` és a felső sáv hangerőgombjai vezérlik). A telepesek teljes alakos, feladatuknak megfelelő figurákkal jelennek meg, egységes izometrikus mélységrendezéssel és épület mögötti áttetsző sziluettel. **Vizuális irány:** a játék első frakciója a **korai magyar / Kárpát-medencei** nép, valódi, éles pixeles **Settlers III–IV jellegű 2D pixel-art** stílussal (`FilterMode::Nearest`). A népfüggetlen táj (`assets/nature/`) és az egyes épületek/karakterek (`assets/factions/magyar/buildings/`, `assets/factions/magyar/people/`) külön fájlokban élnek, hogy önállóan cserélhetők és újragenerálhatók legyenek.

## 6. Hosszú távú irány, még nincs a prototípusban

- **Világ.** Közös, folyamatosan működő, gyakorlatilag végtelen, procedurálisan bővülő térkép. A helyi prototípusban nincs mentés, hálózati szerver vagy offline szimuláció. A szerverarchitektúra nyitott.
- **Uralkodás.** A játékos és a civilizáció külön léteznek. Kilépéskor AI-helytartó veszi át a kormányzást. Lemondáskor a túlélő civilizáció más játékos számára átvehető. Pusztulás után újrakezdés lehetséges.
- **Törvények.** A hagyományos gazdasági beállítások mellett saját, JavaScript-szerű szabályok írhatók majd. A tervezett LLM természetes nyelvből segít szabályt készíteni. Javasolt végrehajtás egy korlátozott, determinisztikus eseménykezelőben, előnézettel. Nincs még nyelv vagy LLM-integráció.
- **Későbbi témák.** Kereskedelem, diplomácia, utak, hidak, erődítések, további termelési láncok. A nyár és tél ötlete felmerült, a prototípusból tudatosan kimaradt.
