import { describe, expect, it } from 'vitest';
import { defaults, validateData } from './protocol';

describe('optional links from the dashboard', () => {
  it('keeps a link that is set and on its own site, and drops the rest', () => {
    const data = defaults().data;
    const links = {
      ...data.links,
      website: 'https://sonora.example.org/',
      x: 'https://x.com/sonora',
      instagram: 'https://www.instagram.com/sonora/',
      telegram: 'https://t.me.evil.example/',
      youtube: 'http://youtube.com/@sonora',
      reddit: '',
    };
    const clean = validateData(JSON.parse(JSON.stringify({ ...data, links })));
    expect(clean.links.website).toBe('https://sonora.example.org/');
    expect(clean.links.x).toBe('https://x.com/sonora');
    expect(clean.links.instagram).toBe('https://www.instagram.com/sonora/');
    expect(clean.links.telegram).toBeUndefined();
    expect(clean.links.youtube).toBeUndefined();
    expect(clean.links.reddit).toBeUndefined();
  });

  it('reads a configuration from before these links', () => {
    const clean = validateData(JSON.parse(JSON.stringify(defaults().data)));
    expect(clean.links.github).toBe('https://github.com/kuberbassi/Sonora');
    expect(clean.links.website).toBeUndefined();
  });
});
