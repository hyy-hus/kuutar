# Seuraava julkaisu

Muutokset, jotka on yhdistetty `main`-haaraan mutta joita ei ole vielä julkaistu. Kun julkaisu tehdään, tämän tiedoston sisältö siirretään julkaisun kuvaukseen ja otsikoiden alla olevat kohdat tyhjennetään.

## Uutta

- Toistuvan varauksen yksittäistä aikaa voi nyt muokata tai sen voi perua muuttamatta sarjan muita aikoja. Varauksen sivulla on kunkin ajan kohdalla valinnat ”Muokkaa tätä aikaa” ja ”Peru tämä aika”. Muokattu tai peruttu aika siirtyy omaksi varauksekseen. (#38)
- Varausmuistutukset: varaaja saa sähköpostimuistutuksen varausta edeltävänä päivänä klo 9. Muistutukset otetaan käyttöön yleisistä asetuksista, ja resurssikohtaisesti ne voi kytkeä päälle tai pois. Viestin sisältöä voi muokata sähköpostipohjissa. (#203)
- Vuosittainen tietojen tarkistus: kun käyttäjän edellisestä tarkistuksesta on kulunut asetettu aika (oletuksena 365 päivää), hän tarkistaa ja vahvistaa nimensä, sähköpostinsa, kielensä ja oletusyhteystietonsa ennen kuin pääsee jatkamaan. Ylläpitäjä voi muuttaa väliä tai poistaa tarkistuksen käytöstä yleisistä asetuksista ja pyytää yksittäistä käyttäjää tarkistamaan tietonsa käyttäjän sivulta. Ylläpitäjän toimiessa käyttäjänä tarkistusta ei kysytä. (#205)
- Varausasetukset-sivu on nyt nimeltään Yleiset asetukset. (#205)
- Kalenterilinkki: omat varaukset voi tilata kalenterisovellukseen (esimerkiksi Google, Apple tai Outlook) Omat tiedot -sivun salaisella linkillä. Kalenterissa näkyvät vahvistetut ja odottavat varaukset, ja se päivittyy itsestään. Linkin voi vaihtaa uuteen, jolloin vanha lakkaa toimimasta. Varauksen sivulla on lisäksi Lisää kalenteriin -painike, joka lataa varauksen ajat kalenteritiedostona. (#206)
- Tapahtumaloki: ylläpitäjät näkevät Ylläpito-valikon Tapahtumaloki-sivulta, kuka teki muutoksia, kirjautui tai yritti kirjautua ja katsoi henkilötietoja, milloin ja mistä IP-osoitteesta. Lokin voi rajata henkilön, kohteen, aikavälin ja epäonnistuneiden pyyntöjen mukaan, ja käyttäjän sivulta pääsee suoraan hänen tapahtumiinsa. Ylläpitäjän toiminnat toisena käyttäjänä näkyvät molempien nimillä. Lähetetyistä tiedoista tallennetaan vain kenttien nimet, ei arvoja. (#32)
- Henkilötiedot: ylläpitäjät voivat hakea Ylläpito-valikon Henkilötiedot-sivulta nimellä, sähköpostilla tai puhelinnumerolla kaiken, mitä henkilöstä on tallennettu: käyttäjätilit (myös poistetut) sekä maininnat muiden varauksissa, palautteissa ja vikailmoituksissa. Henkilön kaikki tiedot voi ladata JSON-tiedostona vastaukseksi tietopyyntöön. Haut ja katselut tallentuvat tapahtumalokiin. (#208)
- Henkilön anonymisointi: tietojen poistopyynnön voi hoitaa Henkilötiedot-sivulta. Henkilön nimi, sähköposti, salasana ja yhteystiedot poistetaan pysyvästi, tulevat varaukset perutaan ilman sähköposti-ilmoitusta ja kirjautuminen estetään. Menneet varaukset ja palautteet jäävät tilastoihin nimellä ”Poistettu käyttäjä”. Muualla tallennetut maininnat, esimerkiksi nimen muiden varausten muistiinpanoissa, voi tyhjentää hakutuloksista kenttä kerrallaan. (#209)
- Sähköpostit-sivu ylläpitäjille: näkee, miten Kuutarin lähettämät sähköpostit ovat menneet perille viestityypeittäin, mihin verkkotunnuksiin toimitus epäonnistuu tai on hidasta ja mitkä viestit eivät menneet perille. Tilat haetaan sähköpostipalvelusta kerran päivässä tai painikkeella. Henkilötiedot-raportissa näkyvät henkilölle lähetetyt sähköpostit. (#211)
- Toimimattomat sähköpostiosoitteet: kun vastaanottava palvelin ilmoittaa, ettei osoitetta ole, Kuutar lakkaa lähettämästä siihen viestejä (kirjautumiskoodit lähetetään silti). Käyttäjää pyydetään korjaamaan tai vahvistamaan osoitteensa seuraavalla käynnillä. Ylläpitäjät näkevät estetyt osoitteet Sähköpostit-sivulla ja voivat poistaa eston. Jos varaajan osoite on estetty, yhteyshenkilö saa viestin silti. (#213)
- Sähköposti-ilmoitukset: käyttäjä voi omista tiedoistaan valita, saako hän muistutukset, palautepyynnöt ja kopiot varauksista, joissa hän on yhteyshenkilönä. Viestit varauksen vastaanottamisesta, vahvistamisesta ja perumisesta sekä kirjautumiskoodit lähetetään aina. Palautetta voi antaa Kuutarissa, vaikka pyyntöä ei lähetettäisi sähköpostilla. Ylläpitäjä näkee valinnat käyttäjän sivulta. (#214)

## Korjattua

- Kirjautumiskoodin pyytäminen ei enää jää jumiin "Lähetetään"-tilaan, vaikka koodi on jo tullut sähköpostiin. Koodin syöttökenttä avautuu heti. (#210)

## Huomioitavaa päivitettäessä

- Varausmuistutukset ovat päivityksen jälkeen pois päältä, kunnes ylläpitäjä ottaa ne käyttöön yleisistä asetuksista. (#203)
- Kaikkia käyttäjiä pyydetään tarkistamaan tietonsa seuraavalla käyntikerralla päivityksen jälkeen. Ylläpitäjäkin tarkistaa ensin omat tietonsa, minkä jälkeen hän voi muuttaa väliä tai poistaa tarkistuksen käytöstä yleisistä asetuksista, jos tarkistusta ei haluta kaikille heti. (#205)
- Tapahtumaloki alkaa tyhjänä: tapahtumat tallentuvat päivityksestä alkaen, ja ne poistetaan automaattisesti vuoden kuluttua. (#32)
- Sähköpostien toimitustilat haetaan vasta, kun tuotantokonttiin on lisätty TEM_SECRET_KEY ja TEM_PROJECT_ID (sähköpostipalvelun lukuoikeudellinen avain). Ilman niitä Sähköpostit-sivu näyttää vain lähetetyt viestit. Sivulla näkyvät vain päivityksen jälkeen lähetetyt sähköpostit. (#211)
