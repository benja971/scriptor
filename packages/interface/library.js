// La bibliothèque : la liste ou la grille des fiches, leurs filtres et le choix de l'affichage.
import { aiInvitation } from './ai-page.js';
import { compact, DEVICE, drawPending, render, saveView, source, ui } from './app-state.js';
import { card } from './card.js';
import { day, dayGroup } from './dates.js';
import { phones } from './devices.js';
import { h, icon, progress } from './dom.js';
import { author, joined, kindOf, length, plural } from './entry.js';
import { ADDERS, byAdder, capital, knownThemes, offersAdders, usefulFilters, VIEWS, visibleEntries } from './filters.js';
import { rearrange, wantsMotion } from './motion.js';
import { empty, entryLink, LOADING, panel, showPressedChip, strip, themeTag, thumbnail } from './parts.js';
import { itemClass, quick } from './quick-actions.js';
import { goBack, route } from './route.js';
import { showAdder } from './sends.js';
import { inProgress, knownAi, laptopStatus, modelNotice, sendSummary } from './status.js';

// Filtre ou trie la liste affichée, qui repart du haut.
export const refine = (change) => {
  const move = wantsMotion() ? rearrange() : null;
  Object.assign(ui, change);
  // Une fiche que le filtre écarte laisse sa place : la liste et la fiche parlent de la même chose.
  const { name, id } = route();
  if (name === 'reel' && !change.view && !visibleEntries().some((entry) => entry.id === id)) history.replaceState(null, '', '#/bibliotheque');
  render();
  for (const node of document.querySelectorAll('[data-scroll="list"]')) node.scrollTop = 0;
  if (change.view) document.querySelector('.item > [aria-current]')?.scrollIntoView({ block: 'nearest' });
  showPressedChip(move ? 'smooth' : 'auto');
  move?.(drawPending);
};

const emptyLibrary = () => {
  const { failure, kind } = source.state;
  if (failure) return empty('La bibliothèque ne se lit pas', failure);
  if (!source.state.loaded) return empty(LOADING);
  if (kind === 'laptop') {
    return empty('Rien pour le moment', 'Colle un premier lien, Mnésie en fera une fiche.', h('button', { class: 'pill primary', type: 'button', onclick: () => showAdder({ typing: true }) }, 'Ajouter un lien'));
  }
  if (source.state.receiving) return empty('Réception en cours', 'Les fiches arrivent de ton PC.');
  return empty(
    source.state.heardAt ? 'Rien pour le moment' : 'En attente de ton PC',
    'Les fiches arrivent dès que ton PC est allumé et connecté.',
    h('button', { class: 'pill', type: 'button', onclick: () => source.resync() }, 'Redemander la bibliothèque'),
  );
};

const row = (entry, current) =>
  h(
    'div',
    { class: itemClass(entry), 'data-entry': entry.id, 'data-move': entry.id },
    h(
      'a',
      { class: 'row', href: entryLink(entry), 'aria-current': entry.id === current && 'true', 'data-id': entry.id, draggable: 'false' },
      thumbnail(entry),
      h(
        'span',
        { class: 'grow' },
        h('strong', {}, entry.title),
        h('span', { class: 'meta only-pc' }, author(entry)),
        h('span', { class: 'meta only-phone' }, joined(themeTag(entry), kindOf(entry) === 'reel' ? length(entry.duration_secs) : author(entry), day.format(entry.added_at * 1000))),
      ),
      themeTag(entry) && h('span', { class: 'tag' }, entry.theme),
      h('time', {}, length(entry.duration_secs)),
    ),
    quick({ entry }, ['claude', 'image', 'link']),
  );

const tile = (entry, current) =>
  h(
    'div',
    { class: itemClass(entry), 'data-entry': entry.id, 'data-move': `tile-${entry.id}` },
    h(
      'a',
      { class: 'tile', href: entryLink(entry), 'aria-current': entry.id === current && 'true', 'data-id': entry.id, draggable: 'false' },
      thumbnail(entry, 24),
      h('span', {}, h('strong', {}, entry.title), h('span', { class: 'meta' }, entry.visual ?? entry.summary ?? '')),
    ),
    quick({ entry }, ['image', 'claude']),
  );

// Sur le PC, les filtres sont la ligne du haut.
const kinds = () => {
  const kind = (name) =>
    h('button', { class: 'kind', type: 'button', 'data-id': `kind-${name}`, 'aria-pressed': String(ui.filter === name), onclick: () => ui.filter !== name && refine({ filter: name }) }, name ?? 'Tout');
  return strip('kinds', { role: 'group', 'aria-label': 'Filtrer' }, [kind(null), usefulFilters().map(kind)]);
};

const option = (label, isChosen, change) =>
  h('button', { class: 'nav', type: 'button', 'aria-pressed': String(isChosen), onclick: () => refine(change) }, icon('check'), label);

// Sur le PC, à côté des filtres : les deux choix s'ajoutent.
const adderMenu = () =>
  offersAdders() &&
  h(
    'details',
    { class: 'menu adders' },
    h('summary', { class: `pill ${ui.adder ? 'on' : ''}` }, ui.adder ? capital(byAdder()) : 'Ajouté par', icon('down', 12)),
    h('div', {}, option('Tous', !ui.adder, { adder: null }), Object.keys(ADDERS).map((name) => option(name, ui.adder === name, { adder: name }))),
  );

const filterMenu = () => {
  const chosen = [ui.filter, ui.adder && byAdder()].filter(Boolean).join(', ');
  return h(
    'details',
    { class: 'menu' },
    h('summary', { class: `round ${chosen ? 'on' : ''}`, 'aria-label': chosen ? `Filtrer : ${chosen}` : 'Filtrer' }, icon('filter')),
    h(
      'div',
      {},
      option('Tout', !chosen, { filter: null, adder: null }),
      usefulFilters().map((name) => option(name, ui.filter === name, { filter: ui.filter === name ? null : name })),
      offersAdders() && h('div', { role: 'group', 'aria-label': 'Ajouté par' }, h('h2', { 'aria-hidden': 'true' }, 'Ajouté par'), Object.keys(ADDERS).map((name) => option(name, ui.adder === name, { adder: ui.adder === name ? null : name }))),
    ),
  );
};

const themeChips = () => {
  const themes = knownThemes();
  if (!themes.length && !ui.theme) return null;
  const chip = (theme, label) =>
    h('button', { class: 'chip', type: 'button', 'data-id': label, 'aria-pressed': String(ui.theme === theme), onclick: () => refine({ theme }) }, label);
  return h('div', { class: 'themes' }, strip('themes', { role: 'group', 'aria-label': 'Thème' }, [chip(null, 'Tout'), themes.map((theme) => chip(theme, VIEWS[theme]))]));
};

const showView = (view) => {
  if (ui.view === view) return;
  saveView(view);
  // La première fiche s'affiche sans être choisie. La grille la perdrait.
  const card = document.querySelector('.split > .card');
  if (card && !compact.matches && route().name !== 'reel') history.replaceState(null, '', entryLink({ id: card.dataset.entry }));
  refine({ view });
};
const viewSwitch = () => {
  const [other, label] = ui.view === 'grid' ? ['list', 'Afficher en liste'] : ['grid', 'Afficher en grille'];
  // WebKitGTK garde l'infobulle d'avant le clic tant que la souris ne bouge pas : elle vaut pour les deux.
  return h('button', { class: 'round', type: 'button', 'data-id': 'view', 'aria-label': label, title: 'Liste ou grille', onclick: () => showView(other) }, icon(other));
};

// Dans l'en-tête plutôt que dans la fiche, pour que le titre garde sa largeur de la vue en liste.
const closeCard = () => h('a', { class: 'round shut', href: '#/bibliotheque', 'aria-label': 'Fermer la fiche', title: 'Fermer la fiche (Échap)', onclick: (event) => (event.preventDefault(), goBack('#/bibliotheque')) }, icon('fold'));

// Une fenêtre étroite du PC n'a pas la colonne de gauche.
const settingsLink = () => h('a', { class: 'round', href: '#/parametres', 'aria-label': 'Paramètres' }, icon('settings'));

export const library = (selected) => {
  const entries = visibleEntries();
  const isGrid = ui.view === 'grid';
  const chosen = entries.find(({ id }) => id === selected) ?? source.state.entries.find(({ id }) => id === selected);
  // La grille prend toute la place tant qu'aucune fiche n'est ouverte.
  const opened = compact.matches ? null : (chosen ?? (isGrid ? null : entries[0]));
  const summary = sendSummary();
  const { unreadable } = source.state;
  const rows = () =>
    [...Map.groupBy(entries, (entry) => dayGroup(entry.added_at))].map(([name, group]) => [h('h2', { class: 'day', 'data-move': name }, name), group.map((entry) => row(entry, opened?.id))]);
  const list = h(
    'section',
    { class: 'scroll list', 'aria-label': 'Fiches', 'data-scroll': 'list' },
    source.state.kind === 'phone' && h('p', { class: 'synced only-phone', role: 'status' }, laptopStatus()),
    source.state.revoked && h('a', { class: 'banner', href: '#/appairer' }, `Relier de nouveau ${DEVICE.this}`),
    modelNotice(),
    aiInvitation(source, knownAi(), render),
    source.state.setup && !phones().length && h('a', { class: 'banner only-phone', href: '#/parametres/appareils' }, icon('phone'), h('span', {}, 'Relier un appareil')),
    unreadable > 0 && h('p', { class: 'banner' }, h('span', { class: 'notice' }, `${plural(unreadable, 'message')} du PC illisible ici. Relie de nouveau ${DEVICE.this}.`)),
    summary && h('button', { class: 'banner only-phone', type: 'button', onclick: () => showAdder() }, inProgress().length ? progress(0.6) : h('i', { class: 'dot' }), h('span', { class: 'grow' }, summary), icon('forward', 13)),
    isGrid ? entries.length > 0 && h('div', { class: 'tiles' }, entries.map((entry) => tile(entry, opened?.id))) : rows(),
    !source.state.entries.length && emptyLibrary(),
    source.state.entries.length > 0 && !entries.length && empty('Rien ici', 'Aucune fiche ne correspond à ces filtres.'),
  );
  const content = opened ? h('div', { class: 'split' }, list, card(opened)) : list;
  const hasEntries = source.state.entries.length > 0;
  if (compact.matches) return panel('Bibliothèque', [hasEntries && [viewSwitch(), filterMenu()], settingsLink()], themeChips(), content);
  const title = ui.theme ? VIEWS[ui.theme] : 'Bibliothèque';
  if (!hasEntries) return panel(title, null, content);
  return h('div', { class: 'panel' }, h('header', { class: 'head line' }, h('h1', { class: 'sr' }, title), kinds(), adderMenu(), opened && isGrid && closeCard(), viewSwitch()), content);
};
