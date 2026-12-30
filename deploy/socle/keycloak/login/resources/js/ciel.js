(function () {
  function element(tag, classe, texte) {
    var el = document.createElement(tag);
    el.className = classe;
    if (texte) el.textContent = texte;
    return el;
  }

  document.addEventListener('DOMContentLoaded', function () {
    var panneau = element('aside', 'plbls-ciel');
    var astre = element('div', 'pc-astre');
    astre.setAttribute('aria-hidden', 'true');
    panneau.appendChild(astre);

    var marque = element('div', 'pc-marque', 'plbls');
    marque.appendChild(element('span', '', '.fr'));
    panneau.appendChild(marque);

    var accroche = element('div', 'pc-accroche');
    accroche.appendChild(element('p', 'pc-surtitre', 'plbls.fr · connexion'));
    var titre = element('p', 'pc-titre', 'Un coin du web tenu entre ');
    titre.appendChild(element('span', '', 'amis'));
    titre.appendChild(document.createTextNode('.'));
    accroche.appendChild(titre);
    panneau.appendChild(accroche);

    panneau.appendChild(element('p', 'pc-pied', "Accès accordé par l'administrateur"));

    document.body.insertBefore(panneau, document.body.firstChild);
    document.body.classList.add('plbls-avec-ciel');
  });
})();
