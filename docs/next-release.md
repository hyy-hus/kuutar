# Seuraava julkaisu

Muutokset, jotka on yhdistetty `main`-haaraan mutta joita ei ole vielä julkaistu. Kun julkaisu tehdään, tämän tiedoston sisältö siirretään julkaisun kuvaukseen ja otsikoiden alla olevat kohdat tyhjennetään.

## Uutta

- Käyttäjä voi kuulua useaan ryhmään. Hän saa kaikkien ryhmiensä oikeudet (näkyvyys, varausoikeus, automaattinen vahvistus, rajoituksista vapautus, varauskierrokset, tiedotteet ja moderointi). Käyttäjälistan joukkotoiminto ja käyttäjien tuonti lisäävät käyttäjät ryhmään poistamatta muita ryhmiä. Tilastoissa usean ryhmän jäsenen varaukset lasketaan jokaiselle hänen ryhmälleen. (#173)

- Moderaattorit: resurssille tai kokoelmalle voi nimetä käyttäjiä tai ryhmiä, jotka hyväksyvät ja hylkäävät sen varaukset, kirjoittavat muistiinpanoja ja tulostavat sopimukset Hyväksynnät- ja Aikataulu-sivuilla. Moderaattori voi päättää varauksesta vain, jos hän moderoi sen kaikkia resursseja. Muita asetuksia moderaattorit eivät voi muuttaa. Moderaattorit nimetään resurssin tai kokoelman muokkauslomakkeessa. (#172)

- Varausikkuna rajaa, kuinka pitkälle eteenpäin käyttäjät voivat varata. Ikkuna voi olla liukuva (esimerkiksi 14 päivää eteenpäin) tai jaksoittainen (esimerkiksi kaksi kuukautta auki, ja seuraava kuukausi avautuu kuun 1. päivänä klo 9). Oletus asetetaan uudella Varausasetukset-sivulla, ja resurssi voi käyttää omaa ikkunaansa. Resurssin aiempi "Varattavissa enintään päivämäärään asti" -kenttä on nyt ikkunan tyyppi "Päivämäärään asti". Ylläpitäjiä ja varauskierrosten hakemuksia ikkuna ei rajoita. (#171)

- Hyväksynnät näyttää nyt kaikki tulevat varauspyynnöt ilman aikarajaa, joten vuoden vaihteessa seuraavan vuoden pyynnöt eivät enää jää näkymättä. Pyynnöt, joiden aika on jo mennyt ilman päätöstä, näkyvät omana kohtanaan, ja ne voi hylätä kerralla. Vahvistetut ja perutut varaukset siirtyivät uudelle Aikataulu-sivulle. (#170)
- Uusi Aikataulu-sivu näyttää valittujen resurssien varaukset viikolta tai kuukaudelta päivittäin. Sivulta voi tulostaa jakson sopimukset, ja jo tulostetut sopimukset on merkitty, joten tulostamattomat voi tulostaa erikseen. (#170)

## Korjattua

- Odottavia ja peruttuja varauksia ei voi enää hakea rajapinnasta kirjautumatta tai tavallisena käyttäjänä. Aiemmin niiden otsikot ja varaajien nimet sai näkyviin suoralla rajapintakutsulla. (#169)

## Huomioitavaa päivitettäessä

- Uusi migraatio siirtää jokaisen käyttäjän nykyisen ryhmän uuteen `user_groups`-tauluun, eikä jäsenyyksiä menetetä. Vanha `users.group_id`-sarake säilyy tietoineen, mutta sovellus ei enää käytä sitä. Ryhmän poistaminen ei enää poista sen käyttäjiä. Kirjautuneet käyttäjät pysyvät kirjautuneina. (#173)

- Uusi migraatio lisää taulun `moderators`. Olemassa olevaan dataan se ei koske. (#172)

- Uusi migraatio lisää resursseille varausikkunan sarakkeet ja taulun `booking_settings`. Oletuksena ikkunaa ei ole, joten varaaminen toimii päivityksen jälkeen kuten ennenkin, kunnes ylläpitäjä asettaa ikkunan. Resurssien olemassa olevat viimeiset varauspäivät siirretään ikkunoiksi "Päivämäärään asti", eikä niitä menetetä. Ero aiempaan: raja koskee nyt varauksen alkua eikä loppua, eikä se rajoita varauskierrosten hakemuksia. (#171)
