// Free Dictionary: an example Glossa JavaScript module.
//
// Uses https://freedictionaryapi.com (free, no key, Wiktionary-backed JSON),
// which does not block cloud/CI runners the way api.dictionaryapi.dev does.
//
// The engine calls `dictionary(req, host)` with
//   req = { text, from, to, exact, options }
// and expects an article back (see docs/modules/protocol.md, "dictionary").
// `host.fetch` is synchronous, so the code reads top to bottom.

function regionFromTags(tags) {
  if (!Array.isArray(tags)) return "";
  for (var i = 0; i < tags.length; i++) {
    var t = String(tags[i] || "");
    if (/Received Pronunciation|\bUK\b|British/i.test(t)) return "UK";
    if (/General American|\bUS\b|American/i.test(t)) return "US";
    if (/Australian|\bAU\b/i.test(t)) return "AU";
  }
  return "";
}

function dictionary(req, host) {
  if (req.from !== "en" && req.from !== "auto") {
    throw new ModuleError("source_language", "Free Dictionary only has English words");
  }
  var word = req.text.trim().toLowerCase();
  if (!word || /\s/.test(word)) {
    throw new ModuleError("bad_request", "look up one word at a time");
  }

  // Answers rarely change: keep them for a day.
  var cacheKey = "v1:entry:" + word;
  var data = host.cache.get(cacheKey);
  if (!data) {
    // A timeout under Glossa's own 30 s for a call, so a stall is reported
    // by the service's name.
    var r = host.fetch("https://freedictionaryapi.com/api/v1/entries/en/" + encodeURIComponent(word), { timeout: 15000 });
    if (r.status === 404) throw new ModuleError("not_found", word);
    if (r.status === 429) throw new ModuleError("rate_limited", "freedictionaryapi.com asks to slow down");
    if (!r.ok) throw new ModuleError("http", "freedictionaryapi.com answered " + r.status);
    data = r.json();
    // Check the shape before using it: a changed answer should say so, not
    // fail with a TypeError further down.
    if (!data || typeof data !== "object" || !Array.isArray(data.entries)) {
      throw new ModuleError("bad_response", "freedictionaryapi.com changed its answer: missing entries list");
    }
    if (!data.entries.length) {
      throw new ModuleError("not_found", word);
    }
    host.cache.set(cacheKey, data, 24 * 3600);
  }

  var limit = Number(req.options.max_definitions) || 4;
  var article = { headword: word, pronunciations: [], explanations: [], examples: [], associations: [] };
  var seenSymbols = {};
  var seenRegions = {};

  data.entries.forEach(function (entry) {
    if (!entry) return;
    (entry.pronunciations || []).forEach(function (p) {
      if (!p || !p.text || seenSymbols[p.text]) return;
      var region = regionFromTags(p.tags);
      if (region && seenRegions[region]) return;
      if (!region && article.pronunciations.length >= 2) return;
      seenSymbols[p.text] = true;
      if (region) seenRegions[region] = true;
      article.pronunciations.push({
        region: region,
        symbol: p.text,
        audio_url: null
      });
    });

    var senses = (entry.senses || []).slice(0, limit);
    var definitions = [];
    senses.forEach(function (s) {
      if (!s || !s.definition) return;
      definitions.push(s.definition);
      (s.examples || []).forEach(function (ex) {
        if (ex) article.examples.push({ source: ex, target: "" });
      });
    });
    if (definitions.length) {
      article.explanations.push({
        part_of_speech: entry.partOfSpeech || "",
        definitions: definitions
      });
    }
    (entry.synonyms || []).forEach(function (s) {
      if (s && article.associations.indexOf(s) < 0) article.associations.push(s);
    });
  });

  if (data.source && data.source.url) article.link = data.source.url;
  host.log("debug", word + ": " + article.explanations.length + " parts of speech");
  return article;
}
