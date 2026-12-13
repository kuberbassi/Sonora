import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { isOwnPage, isPlayerSender, senderOrigin } from './senders.ts';
import { isPlayerUrl, matchPatternsFor } from './site.ts';

const SITES = ['https://sonora.kuberbassi.com', 'http://localhost:5173'];
const BASE = 'chrome-extension://abcdefghijklmnopabcdefghijklmnop/';
const OWN = 'chrome-extension://abcdefghijklmnopabcdefghijklmnop';
const ID = 'abcdefghijklmnopabcdefghijklmnop';

describe('site', () => {
  it('writes manifest patterns for the player path and local development', () => {
    assert.deepEqual(matchPatternsFor(SITES), ['https://sonora.kuberbassi.com/player/*', 'http://localhost/*']);
  });

  it('accepts only the player path on GitHub Pages', () => {
    assert.equal(isPlayerUrl('https://sonora.kuberbassi.com/player/#/home', SITES), true);
    assert.equal(isPlayerUrl('https://sonora.kuberbassi.com/', SITES), false);
    assert.equal(isPlayerUrl('https://sonora.kuberbassi.com/OtherProject/player/', SITES), false);
    assert.equal(isPlayerUrl('https://sonora.kuberbassi.com/Player/', SITES), false);
    // A dot segment is resolved before the path is compared.
    assert.equal(isPlayerUrl('https://sonora.kuberbassi.com/player/../../evil/', SITES), false);
    assert.equal(isPlayerUrl('https://sonora.kuberbassi.com/player/%2e%2e/%2e%2e/evil/', SITES), false);
  });

  it('matches the development origin by port', () => {
    assert.equal(isPlayerUrl('http://localhost:5173/', SITES), true);
    assert.equal(isPlayerUrl('http://localhost:8080/', SITES), false);
    assert.equal(isPlayerUrl('https://localhost:5173/', SITES), false);
  });

  it('refuses look-alike hosts, credentials and odd schemes', () => {
    assert.equal(isPlayerUrl('https://sonora.kuberbassi.com.example.com/player/', SITES), false);
    assert.equal(isPlayerUrl('https://someone@sonora.kuberbassi.com/player/', SITES), false);
    assert.equal(isPlayerUrl('blob:https://sonora.kuberbassi.com/player/x', SITES), false);
    assert.equal(isPlayerUrl('about:srcdoc', SITES), false);
    assert.equal(isPlayerUrl('not a url', SITES), false);
    assert.equal(isPlayerUrl(undefined, SITES), false);
  });
});

describe('senders', () => {
  it('lets the player page in, with or without a reported origin', () => {
    const url = 'https://sonora.kuberbassi.com/player/';
    assert.equal(isPlayerSender({ url, origin: 'https://sonora.kuberbassi.com' }, SITES), true);
    assert.equal(isPlayerSender({ url }, SITES), true); // Firefox's relay: no origin
  });

  it('lets in every page of the live player, hash routes and deep paths included', () => {
    const origin = 'https://sonora.kuberbassi.com';
    for (const url of [
      'https://sonora.kuberbassi.com/player/',
      'https://sonora.kuberbassi.com/player/#/artist/UCabcdefghijklmnopqrstuv',
      'https://sonora.kuberbassi.com/player/#/library/playlists',
      'https://sonora.kuberbassi.com/player/home',
      'https://sonora.kuberbassi.com/player/artist/UCabcdefghijklmnopqrstuv?tab=songs',
      'https://sonora.kuberbassi.com/player/library/playlists#top',
    ]) {
      assert.equal(isPlayerSender({ url, origin }, SITES), true, url);
      assert.equal(isPlayerSender({ url }, SITES), true, url);
    }
  });

  it('refuses a frame whose origin differs from its URL', () => {
    assert.equal(isPlayerSender({ url: 'about:srcdoc', origin: 'https://sonora.kuberbassi.com' }, SITES), false);
    assert.equal(isPlayerSender({ url: 'https://sonora.kuberbassi.com/player/', origin: 'null' }, SITES), false);
    assert.equal(isPlayerSender({ url: 'https://sonora.kuberbassi.com/player/', origin: 'https://example.com' }, SITES), false);
  });

  it('knows its own pages by id and origin', () => {
    assert.equal(isOwnPage({ id: ID, url: `${OWN}/popup.html`, origin: OWN }, BASE, ID), true);
    assert.equal(isOwnPage({ id: ID, url: `${OWN}/popup.html` }, BASE, ID), true);
    assert.equal(isOwnPage({ id: 'other', url: `${OWN}/popup.html` }, BASE, ID), false);
    assert.equal(isOwnPage({ id: ID, url: 'chrome-extension://otherextensionidotherextension/popup.html' }, BASE, ID), false);
    assert.equal(isOwnPage({ id: ID, url: `${OWN}.evil/popup.html` }, BASE, ID), false);
    // The relay content script shares the id but sits on the player's page.
    assert.equal(isOwnPage({ id: ID, url: 'https://sonora.kuberbassi.com/player/' }, BASE, ID), false);
    assert.equal(isOwnPage({ id: ID, url: `${OWN}/popup.html`, origin: 'https://sonora.kuberbassi.com' }, BASE, ID), false);
  });

  it('reports an origin for the refusal message', () => {
    assert.equal(senderOrigin({ url: 'https://example.com/a' }), 'https://example.com');
    assert.equal(senderOrigin({ origin: 'https://example.org', url: 'https://example.com/a' }), 'https://example.org');
    assert.equal(senderOrigin({}), null);
  });
});
