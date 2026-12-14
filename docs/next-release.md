# Seuraava julkaisu

Muutokset, jotka on yhdistetty `main`-haaraan mutta joita ei ole vielä julkaistu. Kun julkaisu tehdään, tämän tiedoston sisältö siirretään julkaisun kuvaukseen ja otsikoiden alla olevat kohdat tyhjennetään.

## Uutta

- Käyttäjät voivat ilmoittaa ongelmista: "Ilmoita ongelmasta" löytyy käyttäjävalikosta (kirjautumattomilla asetusvalikosta) ja sivun alalaidasta. Ilmoituksen mukana tallentuu sivu, selain, versio ja viimeisimmät virheet. Ylläpito näkee ilmoitukset kohdassa Ylläpito → Palaute, voi vastata sähköpostilla ja merkitä ne käsitellyiksi. (#194)
- Tyytyväisyyskysely: kaikille, joilla on ollut varaus, näytetään etusivulla kysely, jossa pyydetään arvosanaa 1–5 sekä vapaata palautetta ja toiveita. Kysely ei näy kaikille yhtä aikaa: kullekin arvotaan oma ajankohta valitun jakson ajalta (oletuksena 30 päivää), ja samalta käyttäjältä kysytään uudelleen aikaisintaan valitun välin jälkeen (oletuksena 90 päivää). Ylläpito ottaa kyselyn käyttöön kohdassa Palaute → Tyytyväisyyskysely (oletuksena pois päältä) ja näkee siellä arvosanojen jakauman ja vastaukset. (#195)
- Palaute varauksista: varauksen päätyttyä varaajan etusivulle tulee kysymys siitä, miten varaus meni (arvosana 1–5), montako osallistujaa oli, oliko tilassa tai välineissä ongelmia ja menikö jotain rikki. Seuraavana aamuna klo 9 lähtee lisäksi sähköposti, toistuvasta varauksesta enintään kerran 30 päivässä. Ylläpito ja tilojen moderaattorit näkevät vastaukset kohdassa Palaute → Varausten palaute ja varauksen sivulla, sekä tilakohtaiset keskiarvot. Ylläpito ottaa toiminnon käyttöön samalla sivulla (oletuksena pois päältä); sähköpostin tekstiä voi muokata sähköpostipohjissa. (#196)

- Omat varaukset jakautuu välilehtiin Tulevat ja Menneet. Tulevat näyttää kaikki tulevat varaukset ilman kuukausittaista selaamista, ja Menneet listaa päättyneet varaukset uusimmasta alkaen. Menneissä näkyy kunkin varauksen palaute: odottavan palautteen voi antaa suoraan listalta (myös ohitetun tai yli kaksi viikkoa vanhan), ja annetun vastauksen voi katsoa. (#197)
- Henkilöhaku: kirjautuneet käyttäjät löytävät yläpalkin haulla henkilöitä nimellä. Henkilön sivulla näkyvät hänen tulevat varauksensa, ja "Näytä kalenterissa" avaa kalenterin, jossa näkyvät vain hänen varauksensa. Kalenteria voi myös suodattaa varaajan mukaan Suodata-valikon uudella Varaaja-kohdalla. Haku löytää vain henkilöt, joilla on kalenterissa näkyviä varauksia viimeisen vuoden ajalta tai tulevaisuudessa, eikä näytä yhteystietoja. (#198)
- Tilastoissa on ylläpidolle uusi Palaute-osio: varausten ja tyytyväisyyskyselyn arvosanojen keskiarvot, jakaumat ja kehitys ajan mittaan, vastausprosentti, osallistujamäärät, ilmoitetut ongelmat ja vahingot tiloittain sekä virheilmoitusten määrä ja käsittelyaika. Osiosta näkee myös, montako ilmoitusta ja vastausta odottaa käsittelyä, ja pääsee suoraan niihin. Muut käyttäjät eivät näe osiota. (#199)

## Korjattua

- Ruotsinkieliset tekstit tilastoissa ja palautesivuilla on tarkistettu ja yhtenäistetty muun sovelluksen kanssa (esimerkiksi varauspyynnöt ovat nyt kaikkialla "förfrågningar"). (#200)
- Palautesivujen välilehtirivillä avoimen välilehden nimi ei näkynyt (tumma teksti tummalla taustalla). Nyt se näkyy. (#200)

## Huomioitavaa päivitettäessä
