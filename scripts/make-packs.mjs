// Writes packs/*.json. The sentences and answers are here; the number words are worked out, so nobody types fifty-nine of them by hand.
// Run: node scripts/make-packs.mjs   (CI fails when the files differ from what this writes)
import { writeFileSync, mkdirSync } from 'node:fs';
const vosk = (name, mb) => ({ url: `https://alphacephei.com/vosk/models/${name}.zip`, mb });
const list = (s) => s.trim().split(/\s+/);
const from = (words, start = 0, step = 1) => Object.fromEntries(list(words).map((w, i) => [w, start + i * step]));

// Words that sound a little like "hey turbo". The recogniser has to choose between them and the real thing, which is what stops "hey, turn it down" from waking it.
const decoys = list(`the a and to of i you he it in that was is turn turned turning term terms true truth trouble tour tore tar toe tow bow bowl bone boat both but be been bro brow
durable turbine turbines turkey tribal trevor terrible toby torpedo turner tournament burger curb herb verb suburb superb disturb hay hate say day they way may play pay hey hi her
hear here have hair head hello okay oh so no go on engine engines engage car burn born bird word heard third`);
const near = (words) => list(words);

const en = {
  code: 'en', name: 'English', english: 'English', locale: 'en-US',
  speech: vosk('vosk-model-small-en-us-0.15', 40), 
  // They read the finished sentence again. NVIDIA's parakeet-tdt_ctc-110m and parakeet-tdt-0.6b-v2 (CC BY 4.0), packed as zips on this repository's release `speech-1`.
  better: [
    { id: 'good', url: 'https://github.com/TurboNZL/turbosuite-app/releases/download/speech-1/parakeet-110m-en.zip', mb: 101, sha256: '6ac46f9080f7db1426d4c19d34515672a1230095db537ca57b152b64ed9f852a' },
    { id: 'best', url: 'https://github.com/TurboNZL/turbosuite-app/releases/download/speech-1/parakeet-600m-en.zip', mb: 473, sha256: '5d422f0871a02a49e2a639db044db70ee8dd7af0fd58d595e4b3ce84d3ac2115' },
  ],
  wake: { phrase: 'hey turbo', decoys: [...new Set(decoys)] },
  numbers: { ...from('zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen'), ...from('twenty thirty forty fifty sixty seventy eighty ninety', 20, 10), a: 1, an: 1, hundred: 100, thousand: 1000 },
  ones: ['a', 'an'], join: ['and'], half: ['half'],
  units: { second: 1, seconds: 1, minute: 60, minutes: 60, hour: 3600, hours: 3600 },
  commands: {
    time: ["what time is it", "what is the time", "what's the time", 'tell me the time'],
    date: ["what day is it (today)?", "what is the date (today)?", "what's the date (today)?", "what's today's date", "what is today's date"],
    timer_set: ['(set|start) (a|the)? timer (for|to)? .length.', '(set|start) a .length. timer', '.length. timer', 'timer (for)? .length.'],
    timer_cancel: ['(cancel|stop|delete|remove|clear) (the|my|all|all the|all my)? (timer|timers)'],
    timer_left: ['how (long|much time) is left (on (the|my) timer)?', "(what's|what is) left on (the|my) timer", 'how much (time)? (is)? left on (the|my) timer', 'how much longer'],
    open: ['(open|launch) (the)? .app. app', '(open|launch) (the)? .app.', 'start the .app. app'],
    home: ['(navigate|drive|take me|go) home', '(get|set|start|give me|plan) (a|the)? (route|navigation|directions) (to|for)? (my)? home', 'directions home', 'take me (to)? my (house|place)'],
    navigate: ['navigate (me)? (to)? .place.', '(drive|take me|directions|route) to .place.', '(get|set|start|give me|plan) (a|the)? (route|navigation|directions) (to|toward|towards) .place.', 'how do i get to .place.'],
    torch_on: ['(turn|switch) on (the|my)? (flashlight|torch|flash light)', '(turn|switch) (the|my)? (flashlight|torch|flash light) on', '(flashlight|torch) on'],
    torch_off: ['(turn|switch) off (the|my)? (flashlight|torch|flash light)', '(turn|switch) (the|my)? (flashlight|torch|flash light) off', '(flashlight|torch) off'],
    stop: ['never mind', 'nevermind', 'forget it', 'cancel', 'stop listening', 'be quiet', 'shut up'],
  },
  say: {
    time: "It's {time}", date: "It's {date}", timer_set: 'Timer set for {length}', timer_cancelled: 'Timer cancelled', timer_none: 'No timer is running', timer_left: '{length} left', timer_done: 'Your timer is done', timer_unclear: 'How long should the timer be?',
    opening: 'Opening {app}', not_installed: "I couldn't find an app called {app}", navigating: 'Taking you to {place}', no_home: 'Add your home address in the settings first', no_place: "I couldn't find {place}",
    torch_on: 'Torch on', torch_off: 'Torch off', unknown: "I don't know that one", no_answer: '{app} did not answer', done: 'Done', failed: 'That did not work',
    hour: 'hour', hours: 'hours', minute: 'minute', minutes: 'minutes', second: 'second', seconds: 'seconds', and: 'and',
  },
};

const deOnes = list('ein zwei drei vier fünf sechs sieben acht neun'), deTens = list('zwanzig dreißig vierzig fünfzig sechzig siebzig achtzig neunzig');
const deNumbers = { ...from('null eins zwei drei vier fünf sechs sieben acht neun zehn elf zwölf dreizehn vierzehn fünfzehn sechzehn siebzehn achtzehn neunzehn'), ein: 1, eine: 1, einen: 1, einer: 1, zwo: 2, hundert: 100, tausend: 1000 };
deTens.forEach((t, i) => { deNumbers[t] = 20 + i * 10; deOnes.forEach((o, j) => { deNumbers[`${o}und${t}`] = 21 + i * 10 + j; }); });
const de = {
  code: 'de', name: 'Deutsch', english: 'German', locale: 'de-DE', speech: vosk('vosk-model-small-de-0.15', 45),
  wake: { phrase: 'hey turbo', decoys: near('hey turm turnen turbine tour tor tür dürfen turnier du der die das und ich ist ja nein bitte hier heute halb oh so wo bus büro turban tuba') },
  numbers: deNumbers, ones: ['ein', 'eine', 'einen', 'einer'], join: ['und'], half: ['halb', 'halbe', 'halben'],
  units: { sekunde: 1, sekunden: 1, minute: 60, minuten: 60, stunde: 3600, stunden: 3600 },
  commands: {
    time: ['wie spät ist es', 'wie viel uhr ist es', 'wieviel uhr ist es'], date: ['welcher tag ist heute', 'welches datum ist heute', 'welches datum haben wir (heute)?', 'der wievielte ist heute'],
    timer_set: ['(stelle|stell|starte|setze) (einen|den)? timer (auf|für|von)? .length.', 'timer (auf|für)? .length.', '(stelle|stell|starte) einen timer von .length.'],
    timer_cancel: ['(stoppe|stopp|lösche|beende) (den|meinen|alle)? timer', 'timer (stoppen|löschen|beenden|abbrechen)', 'brich den timer ab'],
    timer_left: ['wie lange (läuft|geht) der timer noch', 'wie viel zeit ist noch übrig', 'wie lange noch'],
    open: ['(öffne|starte) (die)? app .app.', '(öffne|starte) .app.'],
    home: ['(navigiere|bring mich|fahre|fahr) (mich)? nach hause', 'route nach hause', 'navigation nach hause'],
    navigate: ['(navigiere|bring mich|fahre|fahr) (mich)? (nach|zu|zum|zur) .place.', '(route|navigation) (nach|zu|zum|zur) .place.', 'wie komme ich (nach|zu|zum|zur) .place.'],
    torch_on: ['(taschenlampe|licht) (an|ein)', '(mach|schalte|schalt) die taschenlampe (an|ein)'], torch_off: ['(taschenlampe|licht) aus', '(mach|schalte|schalt) die taschenlampe aus'],
    stop: ['vergiss es', 'schon gut', 'abbrechen', 'sei still', 'stopp'],
  },
  say: {
    time: 'Es ist {time}', date: 'Heute ist {date}', timer_set: 'Timer auf {length} gestellt', timer_cancelled: 'Timer gestoppt', timer_none: 'Es läuft kein Timer', timer_left: 'Noch {length}', timer_done: 'Dein Timer ist abgelaufen', timer_unclear: 'Wie lange soll der Timer laufen?',
    opening: 'Ich öffne {app}', not_installed: 'Ich finde keine App namens {app}', navigating: 'Navigation nach {place}', no_home: 'Trage zuerst deine Adresse in den Einstellungen ein', no_place: 'Ich konnte {place} nicht finden',
    torch_on: 'Taschenlampe an', torch_off: 'Taschenlampe aus', unknown: 'Das kenne ich nicht', no_answer: '{app} hat nicht geantwortet', done: 'Erledigt', failed: 'Das hat nicht geklappt',
    hour: 'Stunde', hours: 'Stunden', minute: 'Minute', minutes: 'Minuten', second: 'Sekunde', seconds: 'Sekunden', and: 'und',
  },
};

const esNumbers = { ...from('cero uno dos tres cuatro cinco seis siete ocho nueve diez once doce trece catorce quince dieciséis diecisiete dieciocho diecinueve veinte veintiuno veintidós veintitrés veinticuatro veinticinco veintiséis veintisiete veintiocho veintinueve'), ...from('treinta cuarenta cincuenta sesenta setenta ochenta noventa', 30, 10), un: 1, una: 1, veintiún: 21, cien: 100, ciento: 100, mil: 1000 };
const es = {
  code: 'es', name: 'Español', english: 'Spanish', locale: 'es-ES', speech: vosk('vosk-model-small-es-0.42', 39),
  wake: { phrase: 'hey turbo', decoys: near('hey ey turco turno tubo tuvo turbio turba turbina tu yo el la los que de en y no sí es hay hoy tú otro todo bueno toro tarde') },
  numbers: esNumbers, ones: ['un', 'una'], join: ['y'], half: ['media', 'medio'],
  units: { segundo: 1, segundos: 1, minuto: 60, minutos: 60, hora: 3600, horas: 3600 },
  commands: {
    time: ['qué hora es', 'dime la hora'], date: ['qué día es (hoy)?', 'qué fecha es (hoy)?', 'a qué estamos (hoy)?'],
    timer_set: ['(pon|inicia|crea|ponme) (un|el)? temporizador (de|para|a)? .length.', 'temporizador (de)? .length.'],
    timer_cancel: ['(cancela|para|detén|borra|quita) (el|los|mi)? (temporizador|temporizadores)'], timer_left: ['cuánto (tiempo)? (queda|falta)', 'cuánto (tiempo)? le queda al temporizador'],
    open: ['(abre|inicia) (la)? aplicación (de)? .app.', '(abre|inicia) .app.'],
    home: ['(llévame|navega|vamos|ir) a (mi)? casa', 'ruta a (mi)? casa'], navigate: ['(llévame|navega|vamos|ir) (a|al|hasta) .place.', '(ruta|cómo llego|cómo llegar) (a|al|hasta) .place.'],
    torch_on: ['(enciende|prende|pon) la linterna'], torch_off: ['(apaga|quita) la linterna'], stop: ['olvídalo', 'déjalo', 'no importa', 'cancela', 'cállate'],
  },
  say: {
    time: 'Son las {time}', date: 'Hoy es {date}', timer_set: 'Temporizador de {length}', timer_cancelled: 'Temporizador cancelado', timer_none: 'No hay ningún temporizador', timer_left: 'Quedan {length}', timer_done: 'El temporizador ha terminado', timer_unclear: '¿De cuánto tiempo?',
    opening: 'Abriendo {app}', not_installed: 'No encuentro una aplicación llamada {app}', navigating: 'Vamos a {place}', no_home: 'Primero añade la dirección de tu casa en los ajustes', no_place: 'No he encontrado {place}',
    torch_on: 'Linterna encendida', torch_off: 'Linterna apagada', unknown: 'Eso no lo sé', no_answer: '{app} no ha respondido', done: 'Hecho', failed: 'No ha funcionado',
    hour: 'hora', hours: 'horas', minute: 'minuto', minutes: 'minutos', second: 'segundo', seconds: 'segundos', and: 'y',
  },
};

const fr = {
  code: 'fr', name: 'Français', english: 'French', locale: 'fr-FR', speech: vosk('vosk-model-small-fr-0.22', 41),
  wake: { phrase: 'hey turbo', decoys: near('hey et tu turbine turc tour tout trop tribu tuba le la les de un une je il est oui non deux beau bureau autour bonjour rue') },
  numbers: { ...from('zéro un deux trois quatre cinq six sept huit neuf dix onze douze treize quatorze quinze seize'), ...from('vingt trente quarante cinquante soixante', 20, 10), une: 1, cent: 100, mille: 1000 },
  ones: ['un', 'une'], join: ['et'], half: ['demi', 'demie'],
  units: { seconde: 1, secondes: 1, minute: 60, minutes: 60, heure: 3600, heures: 3600 },
  commands: {
    time: ['quelle heure est il', 'il est quelle heure', "donne moi l'heure"], date: ['quel jour sommes nous', 'on est quel jour', "quelle est la date (d'aujourd'hui)?", 'quelle date sommes nous'],
    timer_set: ['(mets|lance|règle|démarre) (un|le)? minuteur (de|sur|pour)? .length.', 'minuteur (de)? .length.'],
    timer_cancel: ['(annule|arrête|supprime) (le|mon|les)? (minuteur|minuteurs)'], timer_left: ['combien de temps (reste t il|il reste|reste)', 'il reste combien de temps'],
    open: ["(ouvre|lance) l'application .app.", '(ouvre|lance) .app.'],
    home: ['(ramène moi|emmène moi|va|on rentre) (à la)? maison', 'itinéraire (vers|pour) (la)? maison', 'ramène moi chez moi'], navigate: ['(emmène moi|conduis moi|navigue|va) (à|au|vers|jusqu à) .place.', 'itinéraire (vers|pour|jusqu à) .place.', 'comment aller (à|au) .place.'],
    torch_on: ['allume la (lampe|lampe torche|torche)'], torch_off: ['éteins la (lampe|lampe torche|torche)'], stop: ['laisse tomber', 'oublie', 'annule', 'tais toi'],
  },
  say: {
    time: 'Il est {time}', date: 'Nous sommes le {date}', timer_set: 'Minuteur de {length}', timer_cancelled: 'Minuteur annulé', timer_none: 'Aucun minuteur en cours', timer_left: 'Il reste {length}', timer_done: 'Le minuteur est terminé', timer_unclear: 'Pour combien de temps ?',
    opening: "J'ouvre {app}", not_installed: "Je ne trouve pas d'application appelée {app}", navigating: 'En route vers {place}', no_home: "Ajoutez d'abord votre adresse dans les réglages", no_place: "Je n'ai pas trouvé {place}",
    torch_on: 'Lampe allumée', torch_off: 'Lampe éteinte', unknown: 'Je ne connais pas ça', no_answer: "{app} n'a pas répondu", done: "C'est fait", failed: "Ça n'a pas marché",
    hour: 'heure', hours: 'heures', minute: 'minute', minutes: 'minutes', second: 'seconde', seconds: 'secondes', and: 'et',
  },
};

const itTens = list('venti trenta quaranta cinquanta sessanta settanta ottanta novanta'), itOnes = list('uno due tre quattro cinque sei sette otto nove');
const itNumbers = { ...from('zero uno due tre quattro cinque sei sette otto nove dieci undici dodici tredici quattordici quindici sedici diciassette diciotto diciannove'), un: 1, una: 1, cento: 100, mille: 1000 };
itTens.forEach((t, i) => { itNumbers[t] = 20 + i * 10; itOnes.forEach((o, j) => { const w = (o === 'uno' || o === 'otto' ? t.slice(0, -1) : t) + (o === 'tre' ? 'tré' : o); itNumbers[w] = 21 + i * 10 + j; if (o === 'tre') itNumbers[w.replace('é', 'e')] = 21 + i * 10 + j; }); });
const it = {
  code: 'it', name: 'Italiano', english: 'Italian', locale: 'it-IT', speech: vosk('vosk-model-small-it-0.22', 48),
  wake: { phrase: 'hey turbo', decoys: near('hey ehi turno turco tubo turbina tutto tu il la lo di che è e non sì no io un una dove torno turba turbato bravo') },
  numbers: itNumbers, ones: ['un', 'una', 'uno'], join: ['e'], half: ['mezzo', 'mezza', "mezz'ora"],
  units: { secondo: 1, secondi: 1, minuto: 60, minuti: 60, ora: 3600, ore: 3600 },
  commands: {
    time: ['che ora è', 'che ore sono', "dimmi l'ora"], date: ['che giorno è (oggi)?', 'che data è (oggi)?'],
    timer_set: ['(imposta|metti|avvia|fai partire) (un|il)? timer (di|da|per)? .length.', 'timer (di|da)? .length.'],
    timer_cancel: ['(annulla|ferma|cancella) (il|i|tutti i)? timer'], timer_left: ['quanto (tempo)? manca', 'quanto (tempo)? resta'],
    open: ["(apri|avvia) l'app .app.", '(apri|avvia) .app.'],
    home: ['(portami|andiamo|naviga|vai) a casa', '(percorso|indicazioni) per casa'], navigate: ['(portami|andiamo|naviga|vai) (a|al|alla|verso|fino a) .place.', '(percorso|indicazioni) per .place.', 'come arrivo (a|al|alla) .place.'],
    torch_on: ['accendi la torcia'], torch_off: ['spegni la torcia'], stop: ['lascia stare', 'lascia perdere', 'annulla', 'stai zitto'],
  },
  say: {
    time: 'Sono le {time}', date: 'Oggi è {date}', timer_set: 'Timer di {length}', timer_cancelled: 'Timer annullato', timer_none: 'Nessun timer attivo', timer_left: 'Mancano {length}', timer_done: 'Il timer è finito', timer_unclear: 'Di quanto tempo?',
    opening: 'Apro {app}', not_installed: "Non trovo un'app che si chiama {app}", navigating: 'Andiamo a {place}', no_home: 'Prima aggiungi il tuo indirizzo nelle impostazioni', no_place: 'Non ho trovato {place}',
    torch_on: 'Torcia accesa', torch_off: 'Torcia spenta', unknown: 'Questo non lo so', no_answer: '{app} non ha risposto', done: 'Fatto', failed: 'Non ha funzionato',
    hour: 'ora', hours: 'ore', minute: 'minuto', minutes: 'minuti', second: 'secondo', seconds: 'secondi', and: 'e',
  },
};

// the core compares words without apostrophes
for (const p of [en, de, es, fr, it]) for (const k of ['ones', 'join', 'half']) p[k] = p[k].map((w) => w.replace(/['’]/g, ''));
it.half = ['mezzo', 'mezza']; it.units.mezzora = 1800; // "mezz'ora" is one word: half an hour
mkdirSync('packs', { recursive: true });
for (const p of [en, de, es, fr, it]) writeFileSync(`packs/${p.code}.json`, JSON.stringify(p, null, 1) + '\n');
writeFileSync('packs/index.json', JSON.stringify([en, de, es, fr, it].map((p) => ({ code: p.code, name: p.name, english: p.english, mb: p.speech.mb })), null, 1) + '\n');
