# 08 — Online services: what each game talks to

Every title that opens a socket is listed here, with the routes it calls, what goes in and what
comes back, how the answer is parsed, and — most importantly — **what is still not known**.

Zeeboids is the only one whose protocol is finished; it is documented outside this repository, in
`zeeboids-server/docs/` (`protocolo.md` for the request, `respostas.md` for the reply). Everything
else is a work list. The gap that motivated this document is the **ranking of other titles** —
Zeebo Sports and Zeebo F.C. Foot Camp — which the emulator does not serve today, for two different
reasons that only look alike.

## How to read this

| Mark | Meaning |
|---|---|
| **measured** | Read from the binary, from a capture, or from the emulator's report. The evidence is in the row. |
| **hypothesis** | A reading that fits but has not been settled. Says which instrument would settle it. |
| **unknown** | Nothing yet. Says where to start. |

Rules for whoever fills this in:

- An offset is part of the evidence. A route without an offset is a guess.
- Do not mark a field "measured" because the server answered 200. The game accepting the reply is
  the measurement.
- **The wire is not negotiable.** If the server is tuned until the emulator's delivery path accepts
  it, the result is right here and wrong on a real console. The format is decided by what the game
  does (see [16 — network and the bridge](implementation/16-network-and-the-bridge.md)).

Addresses below are **file offsets inside the `.mod`**, unless the row says otherwise. The module
is mapped with a per-module delta: in `zeeboids.mod` the address equals the file offset (the string
at `0x061ab0` is the one `protocolo.md` quotes at `0x061ab0`), while `tools/disassemble.py` uses
`BASE = 0x10000` for the Z-Wheel's `tectoy.mod`. Measure the delta per module before trusting any
address: take one string pointer out of a trace and subtract its file offset.

## Status at a glance

| Title | App ID | `.mod` | Network | Routes known | Protocol | Server exists |
|---|---:|---|---|---:|---|---|
| Zeeboids | 279382 | `zeeboids.mod` | `IWeb` + firmware POST | 3 | **measured**, complete | yes, outside this repo |
| Zeebo Sports Peteca | 279159 | `zeebopeteca.mod` | `IWeb` (GET) | 2 | in progress | no |
| Zeebo Sports Queimada | 278738 | `dodgeball.mod` | `IWeb` (GET) | 1 | in progress | no |
| Zeebo Sports Vôlei | 278212 | `zeebovolley.mod` | `IWeb` (GET) | 1 | in progress | no |
| Zeebo Sports Tênis | 277534 | `zeebotennis.mod` | `IWeb` (GET) | 1 | in progress | no |
| Zeebo F.C. Foot Camp | 279380 | `footparty.mod` | **none** | 0 | local database (**hypothesis**) | not needed (if that holds) |
| Z-Wheel (shell) | 274755 | `tectoy.mod` | SOAP over HTTPS | 1 | see [14](implementation/14-z-wheel-and-efs2.md) | out of scope |

The Sports and F.C. entries are filled below, with the evidence each fact rests on.

---

## Zeeboids — 279382

**Status: complete.** Three routes, all plain HTTP, POST with an opaque binary body. Summarised
here only so this document stands on its own; the authority is `zeeboids-server/docs/protocolo.md`.

| # | Route | Method | Evidence |
|---:|---|---|---|
| 1 | `http://www.zeeboids.com/zeeboidsService/PHP/Client/import.php` | POST | string at `0x061ab0` |
| 2 | `http://www.zeeboids.com/zeeboidsService/PHP/Client/export.php` | POST | string at `0x0b197c` |
| 3 | `http://www.zeeboids.com/zeeboidsService/PHP/Client/synchronize.php` | POST | string at `0x0b1b2c` |

- **Request headers:** `POST`, `X-Method: POST`, `Content-Type: application/octet-stream` — and
  nothing else. No XML, no form encoding.
- **Request body:** `AES-128-CBC(deflate(";".join(fields)) + IMEI[15] + NUL + zero pad)`. Fixed key
  in the module; the IV is the previous message's last block, so it is often unknowable server
  side. The emulator records the plaintext in the report's `cifrado:` section — use that.
- **Response:** plain text, `;`-separated, never encrypted (`import` alone arrives deflate-compressed,
  inflated by the game with `AEECLSID_UNZIPSTREAM` at `0x93454`).
- **Parsing:** field 0 goes straight through `atoi` (`0x85b7c`), so every field is a number unless
  the deserializer says otherwise; `export` reads `lid;id;zid`, `import` answers
  `lid;id;zid;…`, and `synchronize` is a state machine keyed by negative markers
  (`-20`, `-30`, `-35`, `-40`, `-45`, `-50`, `-55`…`-95`, `-90` = end).
- **What it writes:** `scores_top10`, `scores_zeeboid_neighbours`, `zeeboid_achievement`.

Examples, all from `protocolo.md` (measured on a real capture, plaintext before the cipher):

```
# export, request
350000000000006;1;-2;202CB962AC59075B964B07152D234B70;350000000000006;kaio;1;
01/01/1980;criador;1;…
# export, response  (lid;id;zid — this order, no status field)
7;100001;100001;
# import, request  (always 0;IMEI;lid;zid;md5(password) — look up by zid, not by id)
0;350000000000006;-5;100001;C4CA4238A0B923820DCC509A6F75849B
# import, response (same trio first, then the avatar)
-5;1;100001;<senha>;<IMEI>;<apelido>;<gênero>;<aniversário>;…
# import, error
-1000;-1005;      # -1005 shows "NotInOrbit"; -1001/-1002 show "Unauthorized"
# synchronize, empty request — the shape without content, and -90 closes it
<IMEI>;-5;1;2;-10;11;-15;-25;-90
# synchronize, request with scores — after -15, pairs "id;valor"
<IMEI>;16;18;-5;1;2;-10;2;12;0;0;11;51;0;52;0;…;-15;194;233203;189;1516594530;…;-25;-90
```

**Open question worth recording:** the module has **three** URLs, and the study server implements
**six** PHP files — `lista.php`, `trocas.php` and `zeeboid.php` are not called by `zeeboids.mod`.
Either another client calls them (the Channels app? the admin panel?) or they are inferred
endpoints. Nobody has looked. Instrument: `strings` on `reksio.mod` (Zeebo Channels) and on the
firmware's own modules for `zeeboidsService`.

---

## Zeebo Sports — the Boomerang / ttd family

The four modules measured here are the same engine with a different sport: the same statically
linked `ttdString` / `ttdArray` / `ttdGraphics` code, the same `JoystickPadBoomerang` class, the
same `Boomerang Sports … v %d.%d.%d%s` banner, and the same ranking layer — the method names
`updateRanking`, `getRanking`, `setRanking` appear verbatim in all four. Learn it once and it
transfers; only the **service name** changes.

| Title | Module | Banner string | Service |
|---|---|---|---|
| Peteca | `zeebopeteca.mod` (279159) | `Boomerang Sports Dodgeball v %d.%d.%d%s` — reuses the dodgeball banner | `petecaService` |
| Queimada | `dodgeball.mod` (278738) | none found | `dodgeballService` |
| Vôlei | `zeebovolley.mod` (278212) | `Boomerang Sports Volley v %d.%d.%d` | `volleyService` |
| Tênis | `zeebotennis.mod` (277534) | none found | `tennisService` |

**The service names are English and double-lettered** — `volleyService`, `tennisService` — while
the titles are Portuguese. A query built from the title (`volei`, `tenis`) would hit nothing.

One warning about the scans in `docs/scan/`: the Vôlei report lists no `AEECLSID_WEB`, yet the
module creates it once. The scan simply never reached the ranking screen, so a 30-second scan is
evidence of what ran, never of what does not exist.

### Transport

| Fact | Value | Evidence |
|---|---|---|
| HTTP method | **GET** | header string `X-Method: GET` immediately above each URL |
| Second header | something built with `%02X` (hex) — signature? | `%02X` at `0x04acec` / `0x04adac` (Peteca), `0x05252a` (Queimada) |
| Body | none seen — the parameters are not in any literal | the URL strings end at `.php`, with no `?` and no query format string |
| Response | text, `;`-separated (**hypothesis**, from the shared `ttd` splitter) | same parser family as Zeeboids; to be confirmed by capture |

`X-Method: GET` is an application header, not the HTTP method: on BREW, `IWeb` is a GET client, and
`GetResponse` is what the game calls. It is the opposite of Zeeboids, which never uses `IWeb` for
the request body — the firmware's dispatcher posts it for `SourceFromMemory`. **That difference is
why the existing POST-shaped bridge in `src/machine/net.rs` never saw these games.**

### Routes

| Title | Route | Evidence |
|---|---|---|
| Peteca | `http://www.boomerangsports.com.br/petecaService/OnlineRanking/Client/checkgames.php` | string at `0x04ad08` |
| Peteca | `http://www.boomerangsports.com.br/petecaService/OnlineRanking/Client/client.php` | string at `0x04adc8` |
| Queimada | `http://www.boomerangsports.com.br/dodgeballService/OnlineRanking/Client/client.php` | string at `0x052548` |
| Vôlei | `http://www.boomerangsports.com.br/volleyService/OnlineRanking/Client/client.php` | string at `0x04ab54` |
| Tênis | `http://www.boomerangsports.com.br/tennisService/OnlineRanking/Client/client.php` | string at `0x0452cc` |

`checkgames.php` is **Peteca only**: the other three modules carry a single URL. Whether that is a
different server generation or a screen Peteca alone has is **unknown**; whichever call comes first
on entering the ranking screen tells you.

Notes that save time:

- **Measured at startup:** every Sports title sets `WEBOPT_CONNECTTIMEOUT = 10000` through
  `AddOpt` — the report shows `CONNECTTIMEOUT 10000` within the first seconds, before any screen.
  It is the first proof that the option decoding matches the console's ids.
- The header literal is `'X-Method: GET\r\n'` — the CRLF is **inside the literal**, so it is a raw
  header line handed to `AddOpt` / `AddOptBuffer`, not a name/value pair. `0x0452bc` (Tênis),
  `0x04ab44` (Vôlei), `0x04acf8` and `0x04adb8` (Peteca), `0x052538` (Queimada).
- `%02X` sits immediately before the header in all four (`0x0452b0`, `0x04ab3c`, `0x04acec` /
  `0x04adac`, `0x05252a`). It hex-encodes something into a string; whether that string is a header
  value, a query parameter or a signature is **unknown**.
- There is **no `?` anywhere near the URLs**, and the bytes between `%02X` and the header are NUL
  padding — so the query is assembled from one- and two-character literals (`"?"`, `"&"`, `"="`),
  invisible to a `strings` pass with a four-character minimum. Only the code, or a capture, gives
  the parameter names. `%s%s` at `0x02a928` (Peteca) remains the candidate for "URL + query" —
  **hypothesis**.
- **Literal-pool xref does not work on these modules as-is.** Searching the file for the four-byte
  little-endian value of the URL address finds nothing (`0x0452cc`, `+0x10000` and `−0x10000` all
  absent in `zeebotennis.mod`), because the rodata pointers are relocated at load time. A static
  xref needs the module's relocation table; the cheap instrument is the trace, which prints the
  URL exactly as the game built it.
- The host is `www.boomerangsports.com.br` — **different** from `www.zeeboids.com`, with its own
  service tree. Whether the same operator ran both is not known and does not matter until a reply
  has to be produced.
- Do not chase `%s/%s` at `0x001b00` (Peteca): it belongs to `ttd_packer.cpp`, a file-path builder.

### What is missing, and the instrument for each

| Gap | Instrument | Done when |
|---|---|---|
| Query string of `client.php` | **already possible** — `GetResponse` receives the URL complete, with query, and the report prints it; reach the screen with `--trace` | the report shows the full URL with parameters |
| Meaning of `%02X` / the second header | `AddOpt` / `AddOptBuffer` are recorded now, so the header line and its value appear in the report | the header name and what it signs are known |
| `checkgames.php` request and reply | capture, first call of the screen | its role is written down |
| Response format | feed a candidate body and diff `udata/*.sav` | the fields the parser read show up changed |
| Field count and meaning | same, plus the ranking screen's labels (`xui/…`, `strings/strings.txt`) | column count matches the number of labels |
| Parser address (for a `Bridge`) | xref of the `;` splitter + `atoi`, same shape as Zeeboids' `0x93920` | a Peteca `Bridge` exists, or a reason it is not needed |

The local database is the cheap oracle: `./udata/dodgeball.sav` is a literal string in
`dodgeball.mod`, and the ranking consumer writes there. Feed a body, let the game parse, diff the
file.

### What the emulator records today

`IWeb::GetResponse` **records and refuses** (`src/machine/cipher.rs`): it writes the request to the
report and returns a null response. Two consequences, easy to confuse:

- **The request is fully readable.** The URL arrives as one string, query included, and the option
  list — `{int32 id, void *value}` pairs closed by `WEBOPT_END` — is decoded into the report too.
  `AddOpt` / `AddOptBuffer` are recorded as well, which is where `X-Method: GET\r\n` appears. So
  the route list, the parameters **and** the headers come out of one run that reaches the ranking
  screen, with no new code.
- **The reply is not delivered.** With the connection redirected (`--server`, `ZEEBX_SERVER`) the
  emulator does perform the GET and writes the answer to the report, but hands the game nothing.
  It must not: delivering an `IWebResp` we invented would put invented bytes in front of the
  game's parser. The game takes its failure branch, as before.

What still has to exist to unblock delivery:

1. `IWebResp` as an object the game can hold — the SDK's shape is `AddRef`, `Release`,
   `QueryInterface`, `AddOpt`, `RemoveOpt`, `GetOpt`, `GetInfo` (`sdk/inc/AEEWeb.h`), and the
   console's `IWeb` is **not** the SDK's, so the trace decides what is actually called;
2. the body behind it (`WEBOPT_BODY` is an `ISource`, which the emulator already implements);
3. nothing else. Do not add headers, do not normalize the request, do not follow redirects.

### Appendix — the request in the SDK's own terms

| Fact | Value |
|---|---|
| `IWeb` in SDK 4.0.2 | 8 slots, `GetResponse` at 6 |
| `IWeb` in the console's firmware | **13 slots**, `GetResponse` at **11**, and the only varargs trampoline (`aee_slots::WEB`) |
| `GetResponse` arguments at the console | `r1` = the object again, `r2` = `IWebResp**`, `r3` = `AEECallback*`, URL at `[sp]`, then the option pairs |
| `IWebResp` in the SDK | `IWebOpts` + `GetInfo` → 7 slots; `GetInfo` answers a `WebRespInfo` (`nCode`) |
| Option record | `xOpt { int32 nId; void *pVal; }` — 8 bytes, `WEBOPT_END = 0` |
| Option ids | `METHOD` `0x10001`, `HEADER` `0x10002`, `USERAGENT` `0x10005`, `FLAGS` `0x20001`, `CONNECTTIMEOUT` `0x20005`, `BODY` `0x30001` |

The console's `IWeb` having 13 slots while the SDK's has 8 is the reason this document does not
assume the SDK's `IWebResp` either: the reply object's shape is whatever the game calls, and that
is a trace, not a header.

---

## Zeebo F.C. Foot Camp — 279380

**Measured: this game does not use the network at all.**

| Fact | Evidence |
|---|---|
| No `http` / `https` string anywhere in `footparty.mod` | `strings` over the whole 1,029,216-byte module |
| No `X-Method`, no `.php` | same |
| `AEECLSID_WEB` (`0x01005000`) is never created | the constant does not occur in the module; the scan report lists no `0x01005000` |
| The `0x01005511` seen 62 times is **`AEECLSID_MEDIAPCM`**, not a web class | `src/machine/mod.rs:523` |
| It reads and writes the **shared Zeeboids database** | `zeeboids` at `0x05001c`, `0x050c24`, `0x050e44`; `zeeboid.db` lives in `fs:/zeeboiddata`, shared by every game |

The database vocabulary is right there in the strings — these are the queries the game issues, and
they say exactly what it needs from the Zeeboid data:

| Offset | Name |
|---|---|
| `0x0500f0` | `getLocalIDBySlot` |
| `0x050294` | `getNumberOfZeeboids` |
| `0x050374` | `getZeeboidIDBySlot` |
| `0x050464` / `0x0505f4` / `0x050604` | `getAttributeValue` / `insertAttribute` / `updateAttribute` |
| `0x050718` | `getGameState` |
| `0x050c30` | `getGameTOP10Int` |
| `0x050cec` | `getLastSyncTime` |
| `0x050e50` | `getRankingInt` |
| `0x050f18` | `zeeboidGameRelationExists` |
| `0x050ff4` | `getAchievementCompletedTasks` |
| `0x051228` / `0x051244` | `insertZeeboidAchievement` / `updateZeeboidAchievement` |
| `0x051328` | `getScoreValue` |
| `0x0501fc` | `SELECT version1 FROM assets_path WHERE name='%s';` |

**Hypothesis, and the one that explains the symptom:** Foot Camp's ranking is *not* a route. It is
the same `zeeboid.db` the Zeeboids title fills, read back through `getGameTOP10Int` /
`getRankingInt` / `getScoreValue`; what uploads the scores is Zeeboids' `synchronize`, whose `-15`
section is a sequence of `id;valor` pairs. If that is right, "ranking compatibility" for Foot Camp
is a **schema and row-ownership contract**, not an endpoint — and the reason the ranking is empty
today is that nothing ever wrote those rows.

Instrument to settle it, in order:

1. run `footparty.mod`, open the ranking screen, and watch the SQL the game issues (the emulator's
   `SQLMGR` already logs; check `--trace` for the statements);
2. dump `zeeboid.db` before and after a match;
3. compare the rows Foot Camp *reads* with the rows Zeeboids *writes* (`scores_top10`,
   `scores_zeeboid_neighbours`) — a missing intermediate table (`zeeboid_game_relation`?) would
   answer `zeeboidGameRelationExists` with zero and blank the screen;
4. only then decide whether a server is needed at all.

Corollary for whoever works on the bridge: **there is nothing to serve here.** Do not add a
`footparty.mod` entry to `src/bridge.rs`; the bug, if any, is in the guest's database.

---

## Titles with a URL that is not a service

Recorded so nobody re-opens them:

| Title | String | What it is |
|---|---|---|
| Alice no País das Maravilhas | `wdigreach2.rd.llnwxd.net/…/trailer_mobile.m4v` (2×) | Disney promo trailers, played back as media |
| Reckless Racing | `polarbit.com/scripts/update_lobby2.php` | third-party lobby/update check; the module also has `ranking` strings, unexplored |
| Reckless Racing | `tos.ea.com/legalapp/…` (3×) | licence and privacy pages |
| Zeebo Channels (Opera Mini) | `www.operamini.com/help?version=4.2` | help page of the browser, not a service |
| Z-Wheel | `aquila.tectoy.com.br:8443/WSM/wsm?wsdl` | credit/e-money SOAP, see [14](implementation/14-z-wheel-and-efs2.md) |

The other cached titles — Action Hero 3D, Bad Dudes, Bejeweled Twist, Double Dragon, Magical Drop
3, Pac-Mania, Quake II, Rally Master Pro, Ridge Racer, Tekken 2, Zenonia, Zuma's Revenge, the
Zeebo Extreme series — have **no URL string at all** in their `.mod`, which is a measurement, not a
guess: a game with a hardcoded service has one, as every row above shows.

## CLSIDs worth anchoring a search on

| CLSID | Meaning | Evidence |
|---|---|---|
| `0x01005000` | `AEECLSID_WEB` | `src/machine/mod.rs:673`, mapped to `Interface::Web` in `shell.rs` |
| `0x0100550d` | `AEECLSID_MEDIAUTIL` — **not** `IWeb`, despite older notes | `src/machine/mod.rs:522` |
| `0x01005511` | `AEECLSID_MEDIAPCM` | `src/machine/mod.rs:523` |
| `0x0102c4e8` | `AEECLSID_SQLMGR` | `src/machine/mod.rs:1346` |
| `0x0103d8ec`, `0x0106c411` | created once by every `ttd` title — identity **unknown** | scan reports in `docs/scan/` |

The `0x0100550d` row is a correction: [18](implementation/18-the-z-wheel-carousel.md) and the scan
reports call it `IWeb`, but the class table says media util. A trace that creates `IWeb` and prints
the CLSID would settle it; until then, grepping for `0x0100550d` finds audio, not networking. The
anchor that works is `0x01005000`.

## Adding a game

Copy this skeleton into the right place in this file and fill only what you measured:

```markdown
## <Title> — <App ID>

| Fact | Value | Evidence |
|---|---|---|
| Method | | |
| Class created | | |
| Request body | | |
| Response body | | |
| Parser | | |
| Local database | | |

| Route | Method | Request | Response | Evidence |
|---|---|---|---|---|

**Unknown:** …
```

## Capture recipe

```bash
# the full URL the game asked for, query included, and the `AddOpt` headers
./target/release/zeebx run <game.mod> --trace --seconds=30

# with a study server: the request is recorded, the reply is fetched and recorded, and the game
# still receives nothing (there is no `IWebResp` to give it yet)
ZEEBX_SERVER=127.0.0.1:8080 ./target/release/zeebx run <game.mod> --trace

# the report's network section, without a window
./target/release/zeebx session <game.zip> --seconds=60
```

`--server` (legacy `--servidor`, env `ZEEBX_SERVER`) changes only the destination: path, headers and
body stay exactly what the game built.
