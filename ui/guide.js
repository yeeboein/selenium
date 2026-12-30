import { $, $$, api } from './ui.js';

const tryIt = (label, what) => `<div class="btns"><button class="quiet" data-try='${JSON.stringify(what)}'>${label}</button></div>`;
const lesson = (left, title, body) => `<section class="lesson">${left}<div><h2>${title}</h2>${body}</div></section>`;
const steps = (list) => `<ol>${list.map((x) => `<li>${x}</li>`).join('')}</ol>`;
const shades = (a, b, c) => `<div class="shades"><i style="background:${a}"></i><i style="background:${b}"></i><i style="background:${c}"></i><small>Washed out</small><small>Good</small><small>Too far</small></div>`;
const paint = (...c) => `<div class="paint">${c.map((x) => `<i style="background:${x}"></i>`).join('')}</div>`;
const number = (n) => `<span class="big">${n}</span>`;

// hue: which circle under Color, One color at a time. mix: [shift, strength, brightness]
const color = (name, hue, mix, look, body) => lesson(shades(...look), name, `${body}<p><b>Start with</b> strength ${mix[1]}, brightness ${mix[2]}, shift ${mix[0]}.</p>${tryIt(`Try this ${name.toLowerCase().split(' ')[0]}`, { tool: 'color', hue, mix })}`);
const airline = (id, name, colors, body) => lesson(paint(...colors), name, `${body}${tryIt(`Put it on my photo`, { style: `plane-${id}` })}`);

// A page about one kind of photo: what to aim for, the steps, styles that suit it, common mistakes and how to take it.
const wear = (list) => `<div class="btns">${list.map(([id, name]) => `<button class="quiet" data-try='${JSON.stringify({ style: id })}'>${name}</button>`).join('')}</div>`;
const topic = (title, lead, colors, aim, list, styles, avoid, taking, tool = ['Open Light', 'light']) => () => `<h1>${title}</h1><p class="lead">${lead}</p>
    ${lesson(paint(...colors), 'What to aim for', `<p>${aim}</p>`)}
    ${lesson(number('1'), 'Edit it in this order', `${steps(list)}${tryIt(tool[0], { tool: tool[1], hue: tool[2] })}`)}
    ${lesson(number('2'), 'Styles that suit it', `<p>Press one to see it on your open photo. Undo takes it off again.</p>${wear(styles)}`)}
    ${lesson(number('3'), 'Easy mistakes', `<ul>${avoid.map((x) => `<li>${x}</li>`).join('')}</ul>`)}
    ${lesson(number('4'), 'When you take the photo', `<ul>${taking.map((x) => `<li>${x}</li>`).join('')}</ul>`)}`;

const PAGES = {
  general: ['Any photo', topic('Edit any photo', 'Not sure where to begin? This works for almost everything.', ['#4d7fb8', '#e8dcc6', '#4f7a35'],
    'Bright enough to see everything, with white that looks white and one clear thing to look at.',
    ['Open <b>Crop</b> and straighten it. Cut out anything at the edges that pulls your eye away.', 'Press <b>Just fix the light</b> in Auto.', 'Look at something white. If it looks blue or orange, move <b>Warmth</b> until it is white.', 'Raise <b>Boost dull colors</b> to about 15.', 'Add <b>Clarity</b> and <b>Sharpness</b> last, about 10 to 20 each.', 'Press <b>Hold to see before</b>. If the edit is the first thing you notice, turn it down a bit.'],
    [['true-clean', 'True Clean'], ['true-pop', 'True Pop'], ['film-soft', 'Film Soft']],
    ['Pushing every slider. Three or four small changes usually look better.', 'Adding sharpness before fixing the light.', 'Cropping so tightly that there is no room around the subject.'],
    ['Wipe the lens first.', 'Keep the light behind you or to the side.', 'Take a few, then use Selenium’s sorting to keep the best one.'], ['Open Auto', 'looks'])],
  start: ['Your first plane', () => `<h1>Edit a plane photo in five steps</h1><p class="lead">Go in this order. Each step makes the next one easier.</p>
    ${lesson(number(1), 'Let Selenium go first', `<p>Open your photo and press <b>Style it for me</b>. If you know the airline, pick it from the <b>Planes</b> group in the menu under the styles.</p>${tryIt('Take me there', { tool: 'looks' })}`)}
    ${lesson(number(2), 'Get the light right', `<p>Look at the white part of the plane. It should look white, but you should still see its shape. Too bright? Use <b>Too-bright rescue</b> a little at a time. Dark belly? Raise <b>Shadows</b>.</p>${tryIt('Open Light', { tool: 'light' })}`)}
    ${lesson(number(3), 'Fix the airline’s colors', `<p>Open <b>Color</b>, then <b>One color at a time</b>. Press <b>Pick it from the photo</b> and click the tail. Now you are changing only that color.</p>${tryIt('Open One color at a time', { tool: 'color', hue: 5 })}`)}
    ${lesson(number(4), 'Keep the plane apart from the sky', `<p>If the sky changes when you change the plane, open <b>Object</b> and press <b>Find it for me</b>. Missed a bit? Paint over it with <b>Smart brush</b>. Then tick <b>Only on the object I marked</b> under One color at a time.</p>${tryIt('Open Object', { tool: 'object' })}`)}
    ${lesson(number(5), 'Crop and check', `<p>Leave more space in front of the plane than behind it, so it has room to fly into. Then press <b>See final image</b>.</p>${tryIt('Open Crop', { tool: 'crop' })}`)}`],

  colors: ['Every color', () => `<h1>How to treat each color</h1><p class="lead">Strength makes a color richer. Brightness makes it deeper or lighter. Shift moves it toward its neighbor. Small moves look real.</p>
    ${color('Navy and blue', 5, [-20, 18, 0], ['#7d92dd', '#0f3f9c', '#04082c'], '<p>The hardest one. Bright photos turn navy purple, and strong rescue turns it black.</p><ul><li>Keep <b>Too-bright rescue</b> under about 30 and <b>Remove haze</b> under about 35.</li><li>Raise <b>Shadows</b> to about 40 so the belly keeps its shape.</li><li>If it looks purple, move blue’s shift to the left.</li></ul>')}
    ${color('Teal and turquoise', 4, [14, 32, -4], ['#9fd6d8', '#0a8f97', '#00545c'], '<p>Fades to pale green easily. Move shift to the right if it looks too green, and to the left if it looks too blue.</p>')}
    ${color('Green', 3, [4, 35, 4], ['#b9d8a8', '#3fa535', '#00d800'], '<p>Grass is green too, so it changes with the plane. If the grass starts to glow, lower the strength, or change only the marked plane.</p>')}
    ${color('Yellow', 2, [-10, 70, 0], ['#f3efb4', '#f2c933', '#e08a00'], '<p>Goes lemon or white in bright photos. It can take a lot of strength. A little shift to the left makes it golden.</p>')}
    ${color('Orange', 1, [-10, 60, 4], ['#f6c7a0', '#ff6600', '#c22d00'], '<p>Go for clear orange, not red. Faces and wood are orange as well, so check any people in the photo.</p>')}
    ${color('Red', 0, [0, 50, 0], ['#eda3a3', '#d5121e', '#7a0000'], '<p>Red loses its detail first. Stop when you can still see folds, logos and shadows in it.</p>')}
    ${color('Purple', 6, [-60, 0, 0], ['#c9bfe6', '#5a3a9c', '#27005c'], '<p>On a plane, purple is usually blue that went wrong. This moves it back to blue. If the plane really is purple, leave shift at 0 and use strength instead.</p>')}
    ${color('Pink', 7, [0, 25, 0], ['#f3cfe0', '#d6438a', '#a3005a'], '<p>Pink on white paint is a color cast, not paint. In that case lower the strength, or move <b>Tint</b> to the left.</p>')}
    ${lesson(shades('#ffffff', '#e9ecf1', '#9ba2ad'), 'White', `<p>White paint picks up color from the sky and ground. Good white has soft grey shadows and no blue or pink in it.</p><ul><li>Lower <b>Highlights</b> to about -25 to bring back the shape.</li><li>Looks blue? Add a little <b>Warmth</b>.</li></ul>${tryIt('Try the White plane style', { style: 'plane-white-plane' })}`)}
    ${lesson(shades('#7f8590', '#2b3038', '#000000'), 'Black and dark grey', `<p>Never let it go fully black. Raise <b>Shadows</b> and <b>Blacks</b> until you can see doors and panels, then add <b>Clarity</b>.</p>${tryIt('Try the Dark plane style', { style: 'plane-dark-plane' })}`)}`],

  planes: ['Airlines', () => `<h1>Airline by airline</h1><p class="lead">Each one has a ready style. It adjusts to your photo, and you can fine-tune it after.</p>
    ${airline('ryanair', 'Ryanair', ['#ffffff', '#0f3f9c', '#f2c933'], '<p>Navy, yellow and white. It looks bad when the whole photo is darkened at once: the navy goes black before the sky looks right.</p><ul><li>Fix the light gently, then fix blue and yellow on their own.</li><li>The belly is in shade, so give it <b>Shadows</b>.</li><li>You want to see the edge between the blue belly and the dark wheels.</li></ul>')}
    ${airline('aer-lingus', 'Aer Lingus', ['#ffffff', '#0a8f97', '#3fa535'], '<p>White, teal and a green shamrock. Keep the green clearly different from the teal. For the look of your favorite photo, use <b>Shamrock Blue</b> instead.</p>')}
    ${airline('british-airways', 'British Airways', ['#ffffff', '#10286b', '#d5121e'], '<p>The dark blue belly needs Shadows. The red on the tail needs strength, but stop before it glows.</p>')}
    ${airline('easyjet', 'easyJet', ['#ffffff', '#ff6600'], '<p>Aim for clean orange. If it looks red, move orange’s shift to the right.</p>')}
    ${airline('emirates', 'Emirates', ['#ffffff', '#d5121e', '#0a7a3b', '#b8963e'], '<p>Red and green on the tail, gold lettering on white. A little warmth helps the gold.</p>')}
    ${airline('lufthansa', 'Lufthansa', ['#ffffff', '#0a1d4d'], '<p>Very dark blue on a white body. It is meant to be dark, but you should still see that it is blue.</p>')}
    ${airline('klm', 'KLM', ['#ffffff', '#00a1de', '#0b2a6b'], '<p>Light, bright blue. It is close to the color of a blue sky, so mark the plane with <b>Object</b> first.</p>')}
    ${airline('red-tail', 'Red tails', ['#ffffff', '#d5121e'], '<p>For planes with a red tail, like SWISS. Keep the white cross or logo sharp and the red deep.</p>')}`],

  problems: ['Fix a problem', () => `<h1>What went wrong?</h1><p class="lead">Find the one that looks like your photo.</p>
    ${lesson(paint('#fdfdff', '#dfe4ec'), 'The whole photo is too white', `<p>Press <b>Just fix the light</b>. Parts that are pure white have nothing left to bring back, so the sky there needs <b>Blue sky</b>.</p>${tryIt('Open Auto', { tool: 'looks' })}`)}
    ${lesson(paint('#04082c', '#0f3f9c'), 'The plane’s blue went black', `<p>There is too much rescue or haze removal. Bring both down to about 30, then raise <b>Shadows</b>.</p>${tryIt('Open Light', { tool: 'light' })}`)}
    ${lesson(paint('#5a3a9c', '#0f3f9c'), 'Blue looks purple', `<p>Pick <b>Purple</b> and move its shift left. Do the same with <b>Blue</b>, but less.</p>${tryIt('Fix purple for me', { tool: 'color', hue: 6, mix: [-60, 0, 0] })}`)}
    ${lesson(paint('#ffffff', '#f7f8fb'), 'A white plane disappears into the sky', `<p>Open <b>Object</b> and press <b>Find it for me</b>, or paint over the plane with <b>Smart brush</b>. Can’t see where it ends? Press <b>Show hidden parts</b> first. Then raise <b>Bring it out</b>, or add <b>Blue sky</b>. It will go around the plane.</p>${tryIt('Open Object', { tool: 'object' })}`)}
    ${lesson(paint('#00d800', '#4f7a35'), 'The grass is glowing', `<p>Pick <b>Green</b> and lower its strength.</p>${tryIt('Calm the green', { tool: 'color', hue: 3, mix: [0, -35, -10] })}`)}
    ${lesson(paint('#c8ccd4', '#8f97a6'), 'It looks grainy or crunchy', `<p>Lower <b>Sharpness</b> and <b>Clarity</b>. Too much of both makes the sky noisy and puts halos around the plane.</p>${tryIt('Open Detail', { tool: 'detail' })}`)}
    ${lesson(paint('#6b6f78', '#9aa0ab'), 'The plane is blurry', '<p>Sharpness helps a little, but it can’t rescue a blurry photo. See <b>Better photos</b> for how to stop it next time.</p>')}`],

  camera: ['Better photos', () => `<h1>Get it right in the camera</h1><p class="lead">Five minutes here saves an hour of editing.</p>
    ${lesson(number('S'), 'Use S mode for planes', '<p>Turn the mode dial from <b>M</b> to <b>S</b>. You choose the speed and the camera works out the brightness for you.</p><ul><li>Jets: <b>1/1000</b> or faster.</li><li>Propeller planes: around <b>1/250</b>, so the propeller blurs and doesn’t look frozen.</li><li>Blurred background: <b>1/100</b>, turning smoothly with the plane. Take lots.</li></ul>')}
    ${lesson(number('M'), 'If you stay in M mode', '<p>Your Ryanair photos were taken in <b>M</b> at 1/250. That let in too much light, which is why the skies went white and the navy looks washed out.</p><p>In the same light, use <b>1/1000</b>. The photo gets darker and the plane gets sharper, both from one change.</p>')}
    ${lesson(number('0'), 'Check the brightness setting', '<p>Your Aer Lingus photos had exposure compensation at <b>+3</b>, the brightest side. Set it back to <b>0</b>. If a white plane still looks too bright, try <b>-0.7</b>. Slightly dark is easy to fix. Pure white is not.</p>')}
    ${lesson(number('C'), 'Keep focusing while it moves', '<p>Use continuous focus (<b>AF-C</b>) with burst shooting. Start before the plane is where you want it and keep going until it has passed.</p>')}
    ${lesson(number('☀'), 'Keep the sun behind you', '<p>The side of the plane you can see should be the side that is lit. Early morning and late afternoon give the best color. At midday the belly is always dark.</p>')}
    ${lesson(number('≈'), 'Watch out for hot air', '<p>On warm days, air shimmers above the runway and makes distant planes soft. Get closer, or go early.</p>')}
    ${lesson(number('JPG'), 'Stay on JPEG for now', '<p>RAW files keep more detail, but Selenium can only sort those, not edit them. If your camera offers RAW+JPEG, you get both.</p>')}`],

  family: ['Family and people', topic('Family and people', 'Faces matter most. Get those right and the rest can be a little off.', ['#f3d3bd', '#b97a56', '#5b3a29'],
    'Skin that looks like the person does in real life, whatever their skin tone, with clear, bright eyes.',
    ['Judge <b>Brightness</b> by the faces, not the background.', 'Raise <b>Shadows</b> to about 20 if eyes look dark.', 'Indoor lamps turn everything orange. Move <b>Warmth</b> left until white clothes look white.', 'Faces too red? Under <b>One color at a time</b>, lower the strength of <b>Red</b> a little, then <b>Orange</b>.', 'Use <b>Fix</b> for small spots, and stop there.'],
    [['true-airy', 'True Airy'], ['golden-soft', 'Golden Soft'], ['film-soft', 'Film Soft'], ['mono-soft', 'Mono Soft']],
    ['Too much <b>Clarity</b> or <b>Sharpness</b>. Both make skin look rough.', 'Strong orange or green styles. Skin shows it straight away.', 'Making someone’s skin lighter or darker than it really is.'],
    ['Stand people facing a window and turn the ceiling light off.', 'Hold the camera at eye level. For children, kneel down.', 'Take at least five of a group, because someone always blinks.'])],
  scenery: ['Scenery', topic('Scenery and landscapes', 'Big views often look flatter in a photo than they did in real life. Bring back the depth.', ['#7fb0d8', '#8c9a86', '#4b5a3a'],
    'A sky with detail, a clear front and back, and distance you can feel.',
    ['Straighten the horizon in <b>Crop</b>.', 'Lower <b>Highlights</b> to about -30 to bring back clouds.', 'Raise <b>Shadows</b> to about 20 so the ground isn’t too dark.', 'Use <b>Remove haze</b> at 15 to 30 on far hills.', 'Add <b>Clarity</b>, about 20.'],
    [['true-crisp', 'True Crisp'], ['ocean-clean', 'Ocean Clean'], ['golden-pop', 'Golden Pop'], ['storm-drama', 'Storm Drama']],
    ['Removing all the haze. A little mist makes hills look far away.', 'A sky so blue that it doesn’t match the light on the ground.', 'A tilted sea. People notice it at once.'],
    ['Go in the first or last hour of sun.', 'Put something close in the frame, like a rock, gate or path.', 'Keep the horizon in the top or bottom third.'])],
  sunset: ['Sunsets and sky', topic('Sunsets and skies', 'The color is already there. Your job is to protect it.', ['#f2a65a', '#d9566b', '#4a3b78'],
    'Deep, smooth color, with the ground dark but not a black block.',
    ['Lower <b>Brightness</b> a little. Sunsets look richer when they are darker.', 'Lower <b>Highlights</b> to about -40 around the sun.', 'Raise <b>Warmth</b> to about 15.', 'Under <b>One color at a time</b>, give <b>Orange</b> and <b>Red</b> about 20 strength.'],
    [['sunset-clean', 'Sunset Clean'], ['golden-deep', 'Golden Deep'], ['lavender-soft', 'Lavender Soft']],
    ['Using automatic light fixes and stopping there. They try to make a sunset look like daytime.', 'Pushing color until the sky shows stripes.', 'Lifting <b>Shadows</b> a lot. Dark shapes against the sky look good.'],
    ['Wait 15 minutes after the sun goes down. It often gets better.', 'Set the brightness dial to about -1.', 'Never look at the sun through a camera viewfinder you can see straight through.'])],
  buildings: ['Buildings', topic('Buildings and cities', 'Straight lines and texture make a building look good.', ['#c9b79c', '#8a8f98', '#3b4250'],
    'Walls that stand up straight, clear texture, and stone or glass in its true color.',
    ['In <b>Crop</b>, use <b>Tilt</b> until the middle of the building stands straight.', 'Lower <b>Highlights</b> to about -20 for bright walls and windows.', 'Raise <b>Clarity</b> to about 25 to bring out brick and stone.', 'Raise <b>Sharpness</b> to about 20.', 'Use <b>Fix</b> to take out small things like litter or a bird.'],
    [['true-crisp', 'True Crisp'], ['silver-bold', 'Silver Bold'], ['mono-drama', 'Mono Drama'], ['teal-and-orange-clean', 'Teal and orange Clean']],
    ['So much clarity that there is a glow along the roof.', 'Straightening one wall and leaving the others leaning. Choose the middle.', 'Blue walls in the shade. Add a little <b>Warmth</b>.'],
    ['Step back and keep the camera level. Pointing it up makes buildings lean backward.', 'Light from the side shows texture best.', 'Just after sunset, lit windows look great against a blue sky.'], ['Open Crop', 'crop'])],
  nature: ['Nature and plants', topic('Nature, plants and flowers', 'Green is the color people get wrong most. Real green is calmer than you think.', ['#9bbf6a', '#4f7a35', '#c4507a'],
    'Soft, natural green, with the flower or leaf standing out from what is behind it.',
    ['Pick <b>Green</b> and set its strength to about -15.', 'Move green’s shift a little to the left for warm, sunny leaves.', 'Lower <b>Highlights</b> to about -20 so petals keep their detail.', 'Mark the flower with <b>Object</b>, then make <b>Everything else</b> a bit darker.'],
    [['forest-clean', 'Forest Clean'], ['autumn-clean', 'Autumn Clean'], ['mint-airy', 'Mint Airy']],
    ['Neon grass.', 'Red and pink petals with no detail left. Lower that color’s strength.', 'Too much sharpness on leaves and grass, which makes them look scratchy.'],
    ['Cloudy days are best for flowers and forests.', 'Get down to the height of the flower.', 'Look for a plain, dark background.'], ['Open green', 'color', 3])],
  animals: ['Animals and pets', topic('Animals and pets', 'If the eyes are sharp and bright, the photo works.', ['#c89b6a', '#5d4632', '#1f2126'],
    'Bright eyes and fur you can almost feel.',
    ['Crop in, and leave space on the side it is looking toward.', 'Dark fur: raise <b>Shadows</b> to about 35.', 'White fur: lower <b>Highlights</b> to about -30.', 'Raise <b>Sharpness</b> to about 25 for fur and feathers.', 'Mark the animal with <b>Object</b> and give it a little <b>Brightness</b>.'],
    [['true-crisp', 'True Crisp'], ['golden-soft', 'Golden Soft'], ['forest-deep', 'Forest Deep']],
    ['Making black fur grey by lifting it too far.', 'Turning white fur blue. Add <b>Warmth</b>.', 'Trying to sharpen a blurry animal. Choose another photo instead.'],
    ['Focus on the eye nearest to you.', 'Use 1/500 or faster, and 1/2000 for birds.', 'Don’t use flash. It scares them and makes their eyes glow.'])],
  food: ['Food', topic('Food', 'Warm, bright and simple makes food look tasty.', ['#f0d9a8', '#c9572c', '#5f8a3a'],
    'White plates that look white and food that looks fresh.',
    ['Raise <b>Brightness</b> to about 10.', 'Move <b>Warmth</b> until the plate is white, then add a tiny bit more.', 'Give <b>Red</b> and <b>Orange</b> about 15 strength.', 'Add <b>Clarity</b>, about 12.'],
    [['true-airy', 'True Airy'], ['golden-clean', 'Golden Clean'], ['film-matte', 'Film Matte']],
    ['Blue or green tones, which make food look old.', 'Too much clarity, which makes it look dry.'],
    ['Sit near a window and don’t use flash.', 'Shoot from straight above, or from the height you see it when sitting.', 'Clear away wrappers and used napkins.'], ['Open Color', 'color'])],
  night: ['Night and lights', topic('Night photos and city lights', 'Let the dark parts stay dark. That is what makes the lights shine.', ['#0b1026', '#27408b', '#f5b942'],
    'A dark sky, glowing lights and not too much grain.',
    ['Lower <b>Highlights</b> to about -40 so lights keep their color.', 'Raise <b>Shadows</b> only a little, about 10.', 'Street lamps too orange? Move <b>Warmth</b> left.', 'Move <b>Sharpness</b> slightly left if the sky is grainy.'],
    [['midnight-clean', 'Midnight Clean'], ['cobalt-deep', 'Cobalt Deep'], ['teal-and-orange-pop', 'Teal and orange Pop']],
    ['Brightening it until it looks like daytime. That brings out grain.', 'Using <b>Remove haze</b>, which also brings out grain.'],
    ['Rest the camera on a wall or use a tripod.', 'Use the 2 second timer so pressing the button doesn’t shake it.', 'Go while there is still some blue in the sky.'])],
  vehicles: ['Cars and trains', topic('Cars, trains and buses', 'Everything you know from planes works here too. Paint is paint.', ['#d5121e', '#8a8f98', '#23262d'],
    'Rich paint, clean reflections and wheels that aren’t lost in the dark.',
    ['Raise <b>Shadows</b> to about 30 for wheels and the underside.', 'Lower <b>Highlights</b> to about -25 for shiny reflections.', 'Use <b>Pick it from the photo</b> on the paint, then add 20 to 30 strength.', 'Mark it with <b>Object</b> and make <b>Everything else</b> a little darker.', 'Add <b>Clarity</b>, about 20.'],
    [['true-bold', 'True Bold'], ['jet-crisp', 'Jet Crisp'], ['silver-drama', 'Silver Drama']],
    ['Paint so strong that it loses its curves.', 'A busy background. Crop it, or darken it.'],
    ['Crouch to about headlight height.', 'Stand where the sun lights the side you can see.', 'Stay behind the fence or platform line, always.'])],
  sliders: ['What sliders do', () => `<h1>Every slider in plain words</h1><p class="lead">The arrow next to each slider puts it back to zero, so you can’t break anything.</p>
    ${[['Too-bright rescue', 'Darkens a photo that came out too white, and brings color back. Strong, so go slowly.', 'light'], ['Remove haze', 'Takes off a milky layer. Too much makes dark paint go black.', 'light'], ['Highlights and Whites', 'Highlights are the bright areas, like clouds and white paint. Whites are only the very brightest bits.', 'light'], ['Shadows and Blacks', 'Shadows are the dark areas, like the belly. Blacks are only the very darkest bits.', 'light'], ['Curve', 'Fine control over light. Left side is dark parts, right side is bright parts. A gentle S shape adds punch.', 'light'], ['Boost dull colors', 'Lifts weak colors and leaves strong ones alone. Safer than Color.', 'color'], ['Warmth and Tint', 'Warmth goes from blue to orange. Tint goes from green to pink. Use both to make white look white.', 'color'], ['Clarity', 'Adds depth to shapes. Good on engines and panels, not so good on faces.', 'detail'], ['Sharpness', 'Makes edges crisp. Zoom in to check it.', 'detail']]
      .map(([n, t, tool]) => lesson(`<b>${n}</b>`, '', `<p>${t}</p>${tryIt('Show me', { tool })}`).replace('<h2></h2>', '')).join('')}`],
};

function open(id) {
  $$('#nav button').forEach((b) => b.setAttribute('aria-pressed', b.dataset.page === id));
  $('#page').innerHTML = PAGES[id][1](); $('#page').scrollTop = 0;
}
const GROUPS = [['Basics', ['general', 'colors', 'sliders', 'problems', 'camera']], ['Aviation', ['start', 'planes']], ['Other photos', ['family', 'scenery', 'sunset', 'buildings', 'nature', 'animals', 'food', 'night', 'vehicles']]];
$('#nav').innerHTML = GROUPS.map(([name, ids]) => `<h2>${name}</h2>${ids.map((id) => `<button data-page="${id}">${PAGES[id][0]}</button>`).join('')}`).join('');
$('#nav').onclick = (e) => { const b = e.target.closest('button'); if (b) open(b.dataset.page); };
$('#page').onclick = (e) => { const b = e.target.closest('[data-try]'); if (b) api.guideTry(JSON.parse(b.dataset.try)); };
$$('[data-win]').forEach((b) => { b.onclick = () => api.win(b.dataset.win); });
addEventListener('contextmenu', (e) => e.preventDefault());
open('general');
