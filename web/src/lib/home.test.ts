import assert from 'node:assert/strict';
import { test } from 'node:test';
import { SECTIONS, arrange, clean, defaults, mapPictures, moveItem, picture, placeApp } from './home.ts';

test('anything that is no document becomes the default page', () => {
  for (const raw of [null, undefined, 1, 'x', [], true]) assert.deepEqual(clean(raw), defaults());
  assert.deepEqual(clean(defaults()), defaults());
});

test('choices of the first version move over', () => {
  const home = clean({ wallpaper: 'ocean', customImage: null, showWhere: false, showQuick: false, showStatus: false, showAdmin: true, compact: true, hidden: ['a'], openIn: 'same', pins: ['b', 'c'], icons: { a: 'gitlab' } });
  assert.equal(home.background.source, 'photo');
  assert.equal(home.background.photo, 'ocean');
  assert.equal(home.header.status, false);
  assert.equal(home.view, 'compact');
  assert.equal(home.openIn, 'same');
  assert.deepEqual(home.hidden, ['a']);
  assert.deepEqual(home.pins, ['b', 'c']);
  assert.deepEqual(home.icons, { a: 'gitlab' });
  assert.deepEqual(home.sections.filter((s) => !s.isShown).map((s) => s.id), ['favorites', 'recent', 'guides']);
  assert.ok(home.widgets.length > 0);
});

test('an own picture of the first version stays the background', () => {
  const url = 'data:image/jpeg;base64,AAAA';
  assert.equal(clean({ wallpaper: 'custom', customImage: url }).background.source, 'custom');
  assert.equal(clean({ wallpaper: 'custom', customImage: url }).background.picture, url);
  assert.equal(clean({ wallpaper: 'custom', customImage: null }).background.source, 'photo');
  assert.equal(clean({ wallpaper: 'none' }).background.source, 'none');
});

test('wrong values fall back one by one', () => {
  const home = clean({ version: 2, background: { source: 'art', dim: 900, blur: -4, colors: ['red', '#112233'], picture: 'javascript:alert(1)' }, header: { text: 'x'.repeat(500), clock: 'big' }, width: 3, widgets: [{ id: 'a', kind: 'note', w: 99, h: 0, config: { text: 'hi' } }, { id: 'a', kind: 'note' }, { kind: 'note' }, 7] });
  assert.equal(home.background.source, 'art');
  assert.equal(home.background.dim, 90);
  assert.equal(home.background.blur, 0);
  assert.deepEqual(home.background.colors, ['#1d3b53', '#112233']);
  assert.equal(home.background.picture, null);
  assert.equal(home.header.text.length, 80);
  assert.equal(home.header.clock, 'line');
  assert.equal(home.width, 'normal');
  assert.deepEqual(home.widgets, [{ id: 'a', kind: 'note', title: '', w: 12, h: 1, config: { text: 'hi' } }]);
});

test('a page without widgets stays without widgets', () => {
  assert.deepEqual(clean({ version: 2, widgets: [] }).widgets, []);
});

test('every usual section is there once, own ones stay where they are', () => {
  const home = clean({ version: 2, sections: [{ id: 'admin', title: 'Tools' }, { id: 'own-1', title: 'Kids', apps: ['a', 'b'] }, { id: 'watch', apps: ['b', 'c'], isShown: false }, { id: 'watch' }, { id: 'strange' }] });
  const ids = home.sections.map((s) => s.id);
  assert.equal(new Set(ids).size, ids.length);
  assert.deepEqual([...ids].sort(), [...SECTIONS.map((s) => s.id), 'own-1'].sort());
  assert.ok(ids.indexOf('admin') < ids.indexOf('own-1') && ids.indexOf('own-1') < ids.indexOf('watch'));
  assert.deepEqual(home.sections.find((s) => s.id === 'watch')?.apps, ['c']);
});

test('apps stand where they were put, admin tools stay apart', () => {
  const apps = [
    { id: 'film', purpose: 'watch' },
    { id: 'music', purpose: 'watch' },
    { id: 'grafana', purpose: 'admin' },
    { id: 'odd', purpose: 'unheard' }
  ];
  let sections = clean({ version: 2, sections: [{ id: 'own-1', apps: ['music', 'grafana', 'gone'] }] }).sections;
  let by = arrange(sections, apps);
  assert.deepEqual(by.get('own-1')?.map((a) => a.id), ['music']);
  assert.deepEqual(by.get('watch')?.map((a) => a.id), ['film']);
  assert.deepEqual(by.get('admin')?.map((a) => a.id), ['grafana']);
  assert.deepEqual(by.get('more')?.map((a) => a.id), ['odd']);

  sections = placeApp(sections, ['film'], 'music', 'watch', 'film');
  by = arrange(sections, apps);
  assert.deepEqual(by.get('watch')?.map((a) => a.id), ['music', 'film']);
  assert.deepEqual(by.get('own-1'), []);
});

test('pictures are only pictures', () => {
  assert.equal(picture('https://example.com/a.jpg'), 'https://example.com/a.jpg');
  assert.equal(picture('own:18a-2'), 'own:18a-2');
  for (const bad of ['http://example.com/a.jpg', 'own:../x', 'data:image/svg+xml;base64,AA', 'data:text/html,x', '//x', 5]) assert.equal(picture(bad), null);
});

test('pictures can be exchanged anywhere in the document', () => {
  const home = clean({ version: 2, background: { source: 'custom', picture: 'own:1' }, widgets: [{ id: 'p', kind: 'picture', config: { image: 'own:2', url: 'https://x.y/z' } }] });
  const seen: string[] = [];
  const out = mapPictures(home, (v) => (seen.push(v), v === 'own:1' ? 'own:9' : null));
  assert.deepEqual(seen, ['own:1', 'own:2']);
  assert.equal(out.background.picture, 'own:9');
  assert.deepEqual(out.widgets[0]?.config, { image: null, url: 'https://x.y/z' });
});

test('moving keeps every item', () => {
  assert.deepEqual(moveItem([1, 2, 3], 0, 2), [2, 3, 1]);
  assert.deepEqual(moveItem([1, 2, 3], 2, 0), [3, 1, 2]);
  assert.deepEqual(moveItem([1, 2, 3], 1, 5), [1, 2, 3]);
});
