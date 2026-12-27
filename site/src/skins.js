import { stage } from './stage.js';
import { slab } from './home.js';
import { leaf } from './leaf.js';
import { load } from './skin.js';
import { $ } from './ui.js';

export function enter() {
  stage.rest(0.55);
  slab($('.slab'));
  leaf($('.play'), $('.gallery'), { load });
}
