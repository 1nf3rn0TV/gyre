import { stage } from './stage.js';
import { slab } from './home.js';
import { play } from './play.js';
import { $ } from './ui.js';

export function enter() {
  stage.rest(0.55);
  play($('.play'));
  slab($('.slab'));
}
