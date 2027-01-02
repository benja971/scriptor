// L'adresse de la page, et ce qu'elle dit de l'écran affiché.
import { compact, showRoute } from './app-state.js';

export const route = () => {
  const [name = '', ...rest] = location.hash.replace(/^#\/?/, '').split('/');
  return { name: name || 'bibliotheque', id: decodeURIComponent(rest.join('/')) };
};

// Sur le PC, une fiche ouverte reste à côté de la liste.
export const isInLibrary = () => route().name === 'bibliotheque' || (!compact.matches && route().name === 'reel');

export const goBack = (address) => {
  const { id } = route();
  location.hash = address;
  showRoute();
  document.querySelector(`.item[data-entry="${CSS.escape(id)}"] > :is(a, .row)`)?.focus();
};
