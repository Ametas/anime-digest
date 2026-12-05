// Праздничная надстройка: гирлянда, конфетти, колпак и мишура на знаке, корона Pro, сезонные частицы. Только рисование, без знания о сайте и API:
// когда включать и в каком сезоне, решает приложение. Подключается лениво (`import('@anime-hub/ui/festive')`), чтобы не попадать в основной бандл.
export { fireConfetti } from './confetti';
export { Garland } from './Garland';
export { LogoDeco } from './LogoDeco';
export { type Season, SeasonFx } from './SeasonFx';
