# Kuutar

Kuutar on [Helsingin yliopiston ylioppilaskunnan (HYY)](https://hyy.fi) ajanvarausjärjestelmä HYY:n varattaville tiloille ja resursseille, kuten saunoille, kokoustiloille ja kalustolle. Järjestelmän omistaa ja sitä ylläpitää Helsingin yliopiston ylioppilaskunta.

Nimi tulee muinaissuomalaisesta kuun jumalattaresta Kuuttaresta.

- **Kokeile:** [testiympäristö](#testiympäristö)
- **Aja omalla koneella:** [Käyttöönotto paikallisesti](#käyttöönotto-paikallisesti)
- **Osallistu:** [Osallistuminen](#osallistuminen)

![Kalenterin kuukausinäkymä](docs/screenshots/pages/calendar-month.png)

_Kuva on generoitu keksityllä testidatalla, ks. [Testidata ja kuvakaappaukset](#testidata-ja-kuvakaappaukset)._

## Ominaisuudet

### Varaukset
- **Kalenterinäkymä**: päivä- ja usean päivän näkymä, kuukausinäkymä sekä Resurssi-näkymä, jossa jokaisella valitulla resurssilla on oma sarakkeensa. Puhelimessa kalenteri näkyy listana. Kalenteria voi suodattaa resurssien ja varaajan mukaan, ja päällekkäiset varaukset voi ryhmitellä resurssin tai varaajan mukaan. Uuden varauksen voi aloittaa tuplaklikkaamalla vapaata aikaa.
- **Kertaluonteiset ja toistuvat varaukset**: päivittäin, viikoittain valittuina viikonpäivinä, kuukausittain tai vuosittain toistuvat varaukset loppupäivään asti. Yksittäisen esiintymän voi irrottaa sarjasta. Toistuvuuden voi sallia tai estää resurssikohtaisesti.
- **Useampi resurssi samaan varaukseen**: sama varaus voi koskea esimerkiksi saunaa ja kokoustilaa yhtä aikaa.
- **Päällekkäisyyksien tarkistus**: lomake tarkistaa päällekkäiset varaukset, aikarajoitukset ja varausikkunan jo varausta tehtäessä.
- **Hyväksyntäprosessi**: käyttäjien varaukset ja niiden muutokset jäävät odottamaan ylläpidon tai resurssin moderaattorin hyväksyntää. Resurssin voi asettaa vahvistamaan varaukset automaattisesti kaikille tai valituille ryhmille. Käyttäjä voi perua oman varauksensa.
- **Varausikkunat**: rajaavat, kuinka pitkälle eteenpäin voi varata, joko liukuvasti (esimerkiksi 14 päivää) tai jaksoittain (esimerkiksi seuraava kuukausi avautuu kuun 1. päivänä). Oletus asetetaan koko järjestelmälle, ja resurssi voi käyttää omaansa.
- **Varausjaksot ja varauskierrokset**: resurssin voi varata vain ennalta määritettyinä jaksoina. Suosituille jaksoille voi järjestää varauskierroksen, jossa hakijat asettavat toiveensa tärkeysjärjestykseen ja järjestelmä tekee satunnaistetun jakoehdotuksen ylläpidon muokattavaksi.
- **Omat varaukset**: Tulevat-välilehdellä kaikki tulevat varaukset, Menneet-välilehdellä päättyneet varaukset ja niistä annettu palaute.
- **Etusivu**: tulevat varaukset, juuri nyt vapaana olevat resurssit (Varaa nyt -painikkeella) ja korostetut tiedotteet.
- **Henkilöhaku**: kirjautuneet käyttäjät löytävät henkilöitä nimellä ja näkevät heidän tulevat varauksensa. Yhteystietoja haku ei näytä.
- **Ylläpidon yhteystiedot ja muistiinpanot**: yhteyshenkilö, sähköposti, puhelinnumero ja sisäiset muistiinpanot näkyvät vain ylläpidolle. Varaaja voi jättää ylläpidolle yksityisen viestin.

### Resurssit ja rajoitukset
- **Resurssit ja kokoelmat**: resurssit ryhmitellään kokoelmiin, esimerkiksi rakennuksittain, ja niillä on oma väri ja kuvake. Resurssin voi piilottaa tavallisilta käyttäjiltä tai näyttää vain valituille ryhmille.
- **Monikieliset kuvaukset**: kokoelmille, ryhmille, resursseille ja varauksille voi kirjoittaa muotoillun kuvauksen (otsikot, listat, linkit) suomeksi, ruotsiksi ja englanniksi.
- **Aikarajoitukset**: ajanjaksot, joille ei voi varata, esimerkiksi huoltotöiden ajaksi. Rajoitus voi koskea yhtä tai useampaa resurssia tai kaikkia, se voi toistua, ja tietyt käyttäjäryhmät voidaan vapauttaa siitä.

### Sopimukset
- **Kieliversioidut sopimusasiakirjat**: PDF-sopimukset tallennetaan S3-yhteensopivaan objektitallennukseen. Sopimus voi olla yleinen tai koskea vain tiettyjä resursseja.
- **Ehtojen hyväksyminen**: käyttäjä hyväksyy varaukseen liittyvät voimassa olevat sopimukset ennen varauksen lähettämistä.
- **Sopimusten erätulostus**: ylläpito voi koota valituista varauksista yhden tulostettavan PDF:n. Siinä on jokaiselle varaukselle kansilehti, liittyvät sopimukset ja allekirjoitussivu. Aikataulu-sivulla jo tulostetut sopimukset on merkitty.

### Palaute
- **Ilmoita ongelmasta**: kuka tahansa, myös kirjautumaton, voi ilmoittaa ongelmasta. Ilmoituksen mukana tallentuu sivu, selain, versio ja viimeisimmät virheet, ja ylläpito voi vastata sähköpostilla.
- **Tyytyväisyyskysely**: etusivulla kysytään arvosanaa 1–5 sekä vapaata palautetta ja toiveita. Kysely näytetään kullekin omana satunnaisena ajankohtanaan, ja samalta käyttäjältä kysytään uudelleen vasta valitun välin jälkeen.
- **Palaute varauksista**: varauksen päätyttyä varaajalta kysytään etusivulla ja seuraavana aamuna sähköpostilla, miten varaus meni, montako osallistujaa oli ja oliko ongelmia tai vahinkoja. Moderaattorit näkevät valvomiensa resurssien palautteen.
- Kysely ja varausten palaute ovat oletuksena pois päältä, ja ylläpito ottaa ne käyttöön Palaute-sivuilla.

### Käyttäjät ja ylläpito
- **Kirjautuminen**: salasanalla tai sähköpostiin lähetettävällä kertakäyttökoodilla (OTP, SMTP). Liian monet yritykset lukitsevat kirjautumisen väliaikaisesti.
- **Käyttäjät, ryhmät ja roolit**: ylläpitäjät ja tavalliset käyttäjät. Käyttäjä voi kuulua useaan ryhmään ja saa kaikkien ryhmiensä oikeudet (näkyvyys, varausoikeus, automaattinen vahvistus, rajoituksista vapautus, varauskierrokset ja tiedotteet).
- **Moderaattorit**: resurssille tai kokoelmalle voi nimetä käyttäjiä tai ryhmiä, jotka hyväksyvät ja hylkäävät sen varaukset ja näkevät sen palautteen. Muita asetuksia moderaattorit eivät voi muuttaa.
- **Käyttäjien massarekisteröinti**: CSV- tai TSV-tiedostosta tai leikepöydältä, esikatselun ja rivikohtaisten virheilmoitusten kera.
- **Toimi käyttäjänä**: ylläpitäjä voi siirtyä tavallisen käyttäjän istuntoon esimerkiksi ongelmien selvittämistä varten.
- **Hyväksynnät ja Aikataulu**: odottavat pyynnöt päivittäin ryhmiteltynä joukkotoimintoineen sekä valittujen resurssien vahvistetut varaukset viikolta tai kuukaudelta.
- **Tiedotteet**: ylläpito kirjoittaa tiedotteita kolmella kielellä, ja ne voi kohdistaa ryhmille, ajastaa ja nostaa etusivulle.
- **Tilastot**: kaikille julkisten resurssien käyttö, käyttöaste ja ruuhka-ajat valitulta jaksolta. Kirjautuneet näkevät omat tilastonsa, ja ylläpito lisäksi kaikki resurssit, hyväksymisajat, peruutukset, ryhmien käytön sekä palautteen ja virheilmoitukset.
- **Varausten siirto**: varausten vienti ja tuonti JSON-muodossa ympäristöjen välillä resurssien nimien ja sähköpostiosoitteiden perusteella.
- **Haku**: resurssien, varausten ja henkilöiden pikahaku.

### Outlook-integraatio
- **Outlook-kutsut varauksiksi**: kutsu Outlook-tapahtumaan resurssi ja Kuutarin vastaanottoosoite (jaettu postilaatikko). Kuutar lukee kutsun Microsoft Graphin kautta ja näyttää tapahtuman vahvistettuna varauksena oikealla resurssilla. Päivitykset ja peruutukset seuraavat mukana, myös toistuvat tapahtumat.
- **Outlook on ensisijainen**: tuodut varaukset merkitään Outlook-merkillä, eikä niitä muokata Kuutarissa. Päällekkäisyyksiä ja rajoituksia ei tarkisteta tuonnissa.
- **Asetukset**: resurssille asetetaan sen Outlook-osoite resurssin muokkauksessa, ja palvelimelle `GRAPH_*`-muuttujat (ks. `server/.env.example`). Tila ja käsitellyt viestit näkyvät ylläpidon Outlook-synkronointisivulla.

### Muuta
- **Kolme kieltä**: käyttöliittymä on käännetty suomeksi, ruotsiksi ja englanniksi.
- **Vaalea ja tumma teema** sekä puhelimen kotinäytölle asennettava sovellus (PWA).
- **Avoin rajapinta**: REST-rajapinnan OpenAPI-kuvaus ja Swagger UI osoitteessa `/swagger-ui`.

## Testiympäristö

Kuutaria voi kokeilla testiympäristössä:

**https://kuutar-staging.s3-website.fr-par.scw.cloud/**

Kirjaudu ylläpitäjän tunnuksella:

| Sähköposti | Salasana |
|---|---|
| `admin@admin.fi` | `Admin` |

Testiympäristössä on käytössä vain salasanakirjautuminen. Sähköpostiin lähetettävä kertakäyttökoodi (OTP) ei toimi, koska testiympäristöllä ei ole SMTP-palvelinta määritettynä.

Testiympäristön tiedot voivat muuttua tai nollautua milloin tahansa, joten älä tallenna sinne mitään tärkeää.

## Teknologiat

| Osa | Teknologiat |
|---|---|
| Palvelin (`server/`) | Rust, [Axum](https://github.com/tokio-rs/axum), [SQLx](https://github.com/launchbadge/sqlx), PostgreSQL, [utoipa](https://github.com/juhaku/utoipa) (OpenAPI) |
| Käyttöliittymä (`client/`) | React 19, Vite, [TanStack Router, Query ja Form](https://tanstack.com), Tailwind CSS 4, [Tiptap](https://tiptap.dev), [i18next](https://www.i18next.com), [Biome](https://biomejs.dev) |
| Infrastruktuuri | Docker Compose (paikallinen tietokanta), Scaleway (S3-objektitallennus ja staattinen sivusto), GitHub Actions |

## Käyttöönotto paikallisesti

### Vaatimukset

- [Docker](https://docs.docker.com/get-docker/) ja Docker Compose
- [Rust](https://rustup.rs) (stable, vähintään 1.85 Rust 2024 -editiota varten)
- [Node.js](https://nodejs.org) 24 ja [pnpm](https://pnpm.io) 10

### 1. Tietokanta

Kopioi juuren ympäristömuuttujat ja käynnistä PostgreSQL:

```sh
cp .env.example .env   # muokkaa halutessasi DB_USER, DB_PASSWORD ja DB_NAME
docker compose up -d
```

Tietokanta on nyt osoitteessa `localhost:5432`. Mailpit (paikallinen sähköpostipalvelin) vastaanottaa lähetetyt viestit portissa 1025, ja ne näkyvät osoitteessa http://localhost:8025.

### 2. Palvelin

```sh
cd server
cp .env.example .env   # päivitä DATABASE_URL vastaamaan juuren .env-tiedostoa
cargo run
```

Palvelin ajaa käynnistyessään tietokantamigraatiot automaattisesti. Jos ylläpitäjää ei vielä ole, se luo sellaisen tunnuksilla `SEED_ADMIN_EMAIL` ja `SEED_ADMIN_PASSWORD` (oletuksena `admin@localhost` / `Admin`).

Palvelin kuuntelee oletuksena osoitetta `http://127.0.0.1:3000`. Rajapinnan dokumentaatio löytyy osoitteesta http://127.0.0.1:3000/swagger-ui.

**Valinnaiset palvelut:**
- **S3-objektitallennus**: palvelin vaatii `S3_*`- ja `AWS_*`-muuttujat käynnistyäkseen. Paikallisesti mitkä tahansa arvot riittävät, mutta sopimus-PDF:ien lataaminen ja tulostus vaativat toimivan S3-yhteensopivan tallennuksen.
- **SMTP**: `server/.env.example` osoittaa paikalliseen Mailpitiin. Tuotannossa aseta `SMTP_HOST`, `SMTP_USERNAME` ja `SMTP_PASSWORD` (sekä tarvittaessa `SMTP_PORT`, `SMTP_TLS` ja `SMTP_FROM_EMAIL`), jos haluat käyttää sähköpostiin lähetettäviä kirjautumiskoodeja. Ilman palvelinta salasanakirjautuminen toimii normaalisti.

### 3. Käyttöliittymä

```sh
cd client
cp .env.example .env   # VITE_API_URL osoittaa palvelimeen
pnpm install
pnpm run dev
```

Käyttöliittymä aukeaa osoitteeseen http://localhost:5173. Jos portti on jo varattu, Vite kertoo siitä virheilmoituksella eikä vaihda porttia, joten osoite pysyy aina samana.

Kirjaudu sisään palvelimen luomilla ylläpitäjän tunnuksilla.

## Kehitys

### Hyödyllisiä komentoja

| Komento | Kuvaus |
|---|---|
| `cargo test` (`server/`) | Ajaa yksikkö- ja integraatiotestit. Integraatiotestit tarvitsevat käynnissä olevan PostgreSQL:n (`DATABASE_URL`). |
| `cargo sqlx prepare -- --all-targets` (`server/`) | Päivittää `.sqlx`-välimuistin SQL-kyselyiden muuttuessa. Tarvitaan, jotta palvelimen voi kääntää ilman tietokantaa (CI ja Docker). |
| `cargo run --bin seed -- --size prod --reset` (`server/`) | Täyttää paikallisen tietokannan keksityllä testidatalla, ks. [Testidata ja kuvakaappaukset](#testidata-ja-kuvakaappaukset) |
| `pnpm test` (`client/`) | Yksikkö- ja komponenttitestit (vitest) |
| `pnpm storybook` (`client/`) | Käynnistää Storybookin komponenttien selaamiseen. `pnpm test:stories` ajaa tarinat testeinä |
| `pnpm e2e` (`client/`) | Playwright-päästä päähän -testit omalla tietokannallaan |
| `pnpm screenshots` (`client/`) | Päivittää `docs/screenshots`-kuvakaappaukset, ks. [Testidata ja kuvakaappaukset](#testidata-ja-kuvakaappaukset) |
| `pnpm check` (`client/`) | Biome-lint ja -muotoilu |
| `pnpm typecheck` (`client/`) | TypeScript-tyyppitarkistus |
| `pnpm build` (`client/`) | Tuotantoversio hakemistoon `client/dist` |
| `pnpm generate:api` (`client/`) | Päivittää rajapinnan tyypit (`src/api/schema.d.ts`) käynnissä olevan palvelimen OpenAPI-kuvauksesta |
| `pnpm generate-routes` (`client/`) | Päivittää TanStack Routerin reittipuun |

### Hakemistorakenne

```
kuutar/
├── compose.yml              # Paikallinen PostgreSQL ja Mailpit
├── server/                  # Rust-palvelin
│   ├── migrations/          # SQL-migraatiot (ajetaan käynnistyksessä)
│   ├── src/domains/         # Toiminnot aiheittain: auth, reservations, resources, contracts, …
│   ├── tests/               # Rajapinnan integraatiotestit
│   └── .sqlx/               # SQLx:n offline-kyselyvälimuisti
├── docs/screenshots/        # Julkaisun mukaiset kuvakaappaukset (generoidaan, ks. alla)
├── client/                  # React-käyttöliittymä
│   ├── messages/            # Käännökset: fi.json, sv.json, en.json
│   └── src/
│       ├── api/             # Rajapinta-asiakas ja generoidut tyypit
│       ├── components/      # Jaetut komponentit
│       ├── hooks/           # TanStack Query -hookit
│       └── routes/          # Sivut (tiedostopohjainen reititys)
└── .github/workflows/       # CI ja testiympäristön julkaisu
```

### Testidata ja kuvakaappaukset

**Testidata.** Tyhjässä paikallisessa tietokannassa ei ole paljon nähtävää, joten palvelimen mukana tulee generaattori, joka luo tuotantoa vastaavan, kokonaan keksityn aineiston: noin 235 käyttäjää, yli 300 varausta, toistuvia varauksia, varauskierroksia, rajoituksia ja resurssien eri asetusyhdistelmiä.

```sh
cd server
cargo run --bin seed -- --size prod --reset   # tai --size small
```

- Kaikki käyttäjät ovat osoitteessa `@example.test` ja salasana on `dev-password` (esim. `admin@example.test`). Tuotantodataa tai oikeita nimiä ei käytetä.
- Sama `--seed` ja `--anchor` (päivämäärä) tuottavat aina saman aineiston. `--reset` poistaa vain generaattorin luomat rivit, joten omat testitietosi säilyvät.
- Generaattori kieltäytyy toimimasta, jos tietokanta ei ole `localhost`. Kun lisäät uuden ominaisuuden, laajenna generaattoria (`server/src/seed/mock.rs`) niin, että myös uusi tapaus on aineistossa.

**Kuvakaappaukset.** `docs/screenshots/pages/` sisältää kuvakaappauksen jokaisesta sivusta nykyisestä versiosta. Kuvat generoidaan automaattisesti testidatasta, ja repositoriossa on aina vain uusimmat.

```sh
cd client
E2E_ADMIN_DATABASE_URL='postgres://KÄYTTÄJÄ:SALASANA@localhost:5432/postgres' pnpm screenshots
```

- Komento käynnistää oman tietokannan (`kuutar_e2e`), palvelimen (portti 3100) ja käyttöliittymän (portti 5174), joten käynnissä oleva kehitysympäristö ei häiriinny. Tunnuksilla pitää olla oikeus luoda ja poistaa tietokantoja, kuten `pnpm e2e`:ssä.
- Ensimmäisellä ajolla Playwright saattaa tarvita selaimen: `pnpm exec playwright install chromium`.
- Ajo korvaa koko `docs/screenshots/pages/`-hakemiston. Tarkista uudet kuvat silmämääräisesti ja committaa ne kaikki yhdessä (`docs: update screenshots`).
- **Päivitä kuvakaappaukset vähintään ennen jokaista julkaisua**, sekä silloin kun käyttöliittymämuutos tekee vanhoista kuvista harhaanjohtavia. Kun lisäät, poistat tai nimeät uudelleen sivun (`client/src/routes/`), päivitä sivulista tiedostossa `client/e2e/screenshots/pages.spec.ts`.

### Jatkuva integraatio

Jokaisessa pull requestissa ajetaan:
- **Client checks**: `biome ci` ja `tsc --noEmit`
- **Server checks**: `cargo test` PostgreSQL 18 -tietokantaa vasten

Muutokset `main`-haaraan julkaistaan automaattisesti testiympäristöön.

## Osallistuminen

Kaikenlainen osallistuminen on tervetullutta, oli kyse virheilmoituksista, parannusehdotuksista, käännöksistä tai koodista!

1. **Ilmoita ongelmasta tai ideasta** [GitHub-issuena](https://github.com/hyy-hus/kuutar/issues). Isommista muutoksista kannattaa keskustella issuessa ennen toteutusta.
2. **Tee muutokset omaan haaraan**, esimerkiksi `feat/varausten-vienti` tai `fix/kalenterin-aikavyohyke`.
3. **Kirjoita commit-viestit [Conventional Commits](https://www.conventionalcommits.org) -muodossa**, esimerkiksi `feat(client): …`, `fix(server): …` tai `docs: …`.
4. **Avaa pull request** `main`-haaraan ja kerro, mitä muutit ja miten sen voi testata.

Muistilista:
- **Käännökset**: kaikki käyttöliittymän tekstit kulkevat `t()`-funktion kautta, ja uudet avaimet lisätään kaikkiin kolmeen tiedostoon `client/messages/` (fi, sv, en).
- **SQL-kyselyt**: kun muutat kyselyitä, aja `cargo sqlx prepare -- --all-targets` ja lisää muuttunut `.sqlx`-hakemisto committiin.
- **Rajapinta**: kun muutat sitä, päivitä käyttöliittymän tyypit komennolla `pnpm generate:api`.
- **Tarkistukset**: varmista ennen pull requestia, että `pnpm check`, `pnpm typecheck`, `pnpm test` ja `cargo test` menevät läpi.
- **Julkaisu**: päivitä kuvakaappaukset (`pnpm screenshots`) ennen jokaista julkaisua, ks. [Testidata ja kuvakaappaukset](#testidata-ja-kuvakaappaukset).

## Lisenssi

Kuutar on julkaistu [Apache License 2.0](LICENSE) -lisenssillä.
