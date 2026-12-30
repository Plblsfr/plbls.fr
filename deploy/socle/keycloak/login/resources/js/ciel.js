(function () {
  var TEXTES = {
    fr: { surtitre: 'plbls.fr · connexion', debut: 'Un coin du web tenu entre ', mot: 'amis', pied: "Accès accordé par l'administrateur" },
    en: { surtitre: 'plbls.fr · sign in', debut: 'A corner of the web kept by ', mot: 'friends', pied: 'Access granted by an administrator' },
  };

  function element(tag, classe, texte) {
    var el = document.createElement(tag);
    el.className = classe;
    if (texte) el.textContent = texte;
    return el;
  }

  document.addEventListener('DOMContentLoaded', function () {
    var t = TEXTES[(document.documentElement.lang || 'fr').slice(0, 2)] || TEXTES.fr;

    var panneau = element('aside', 'plbls-ciel');
    var astre = element('div', 'pc-astre');
    astre.setAttribute('aria-hidden', 'true');
    panneau.appendChild(astre);

    var marque = element('div', 'pc-marque', 'plbls');
    marque.appendChild(element('span', '', '.fr'));
    panneau.appendChild(marque);

    var accroche = element('div', 'pc-accroche');
    accroche.appendChild(element('p', 'pc-surtitre', t.surtitre));
    var titre = element('p', 'pc-titre', t.debut);
    titre.appendChild(element('span', '', t.mot));
    titre.appendChild(document.createTextNode('.'));
    accroche.appendChild(titre);
    panneau.appendChild(accroche);

    panneau.appendChild(element('p', 'pc-pied', t.pied));

    document.body.insertBefore(panneau, document.body.firstChild);
    document.body.classList.add('plbls-avec-ciel');
  });
})();
