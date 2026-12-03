# Seuraava julkaisu

Muutokset, jotka on yhdistetty `main`-haaraan mutta joita ei ole vielä julkaistu. Kun julkaisu tehdään, tämän tiedoston sisältö siirretään julkaisun kuvaukseen ja otsikoiden alla olevat kohdat tyhjennetään.

## Uutta

## Korjattua

- Kirjautumis-, sähköpostikoodi- ja rekisteröitymisyrityksiä rajoitetaan nyt. Liian monen yrityksen jälkeen näytetään, kuinka monen minuutin kuluttua voi yrittää uudelleen. (#156)
- Kirjautuminen on paremmin suojattu: lyhytikäistä käyttöoikeustunnistetta ei enää tallenneta selaimen muistiin, ja sovellus sallii skriptit ja yhteydet vain omista lähteistään. Kirjautuneet käyttäjät pysyvät kirjautuneina päivityksen jälkeen. (#164)

## Huomioitavaa päivitettäessä

- Uusi valinnainen asetus `TRUSTED_PROXY_HOPS` (oletus 3, joka sopii Scalewayn Serverless Containersiin) kertoo, montako välityspalvelinta on palvelimen edessä. Sitä käytetään käyttäjän IP-osoitteen tunnistamiseen yritysrajoissa ja istuntolistassa. (#156, #166)
