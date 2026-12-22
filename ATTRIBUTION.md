# huh?'s language model: where its training text comes from

huh?'s language model is a table of numbers learnt from the texts below, together with a list of about 139,000 words
that occur in them (each at least 20 times) and how often each occurs. It holds no passage of these texts longer than
a word and cannot give one back. Only text whose licence explicitly allows commercial use went into it. Their licences
ask for credit, so this notice ships with the model.

- **Tatoeba** ([tatoeba.org](https://tatoeba.org)), sentences by Tatoeba's contributors, licensed
  [CC BY 2.0 FR](https://creativecommons.org/licenses/by/2.0/fr/). Each sentence's author is on its Tatoeba page.
- **Common Voice** sentence collection by Mozilla and Common Voice's contributors
  ([github.com/common-voice/common-voice](https://github.com/common-voice/common-voice)), dedicated to the public
  domain under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).
- **Wikidata** labels and descriptions by Wikidata's contributors ([wikidata.org](https://www.wikidata.org)),
  dedicated to the public domain under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).
- **OpenAssistant oasst2** by the OpenAssistant contributors, [huggingface.co/datasets/OpenAssistant/oasst2](https://huggingface.co/datasets/OpenAssistant/oasst2),
  licensed [Apache-2.0](https://www.apache.org/licenses/LICENSE-2.0).
- **Global Voices** news stories by Global Voices' authors and translators ([globalvoices.org](https://globalvoices.org)),
  licensed [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/), through OPUS ([opus.nlpl.eu](https://opus.nlpl.eu),
  release v2018q4) and through OpenLID. Each story names its author on its Global Voices page.
- **DGT-TM**, the translation memory of the European Commission's Directorate-General for Translation
  ([joint-research-centre.ec.europa.eu](https://joint-research-centre.ec.europa.eu/language-technology-resources/dgt-translation-memory_en)),
  Croatian, as compiled in OPUS's release DGT v2021 (the latest update used: 2021). © European Union. The
  European Commission retains ownership of the data; reused under Commission Decision 2011/833/EU. The Commission
  is not liable for any consequence of this reuse.
- **Wikinews** in Bosnian and Serbian by Wikinews contributors ([wikinews.org](https://www.wikinews.org)), dump of
  1 November 2026, licensed [CC BY 2.5](https://creativecommons.org/licenses/by/2.5/) (text contributed until
  January 2025) and [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) (text contributed since). Each
  article's authors are in its page history.
- **Asian Language Treebank (ALT) Parallel Corpus** by NICT, Japan
  ([nict.go.jp](https://www2.nict.go.jp/astrec-att/member/mutiyama/ALT/)), licensed
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/); translations of English Wikinews stories (CC BY 2.5).
- **ParlaMint 4.1**, multilingual comparable corpora of parliamentary debates, by Erjavec et al. (2024)
  ([hdl.handle.net/11356/1912](http://hdl.handle.net/11356/1912), CLARIN.SI), licensed
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- **PMIndia v1** by Haddow and Kirefu (2020) ([data.statmt.org/pmindia](https://data.statmt.org/pmindia/)),
  licensed [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), made from the news updates of the Prime
  Minister of India ([pmindia.gov.in](https://www.pmindia.gov.in/en/news-updates/)), © Government of India, whose
  website allows its material to be reproduced with the source acknowledged.
- From **OpenLID**'s dataset (Burchell et al. 2023, [github.com/laurieburchell/open-lid-dataset](https://github.com/laurieburchell/open-lid-dataset)):
  - **MIZAN** by Kashefi (2018), [github.com/omidkashefi/Mizan](https://github.com/omidkashefi/Mizan),
    licensed [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
  - **HKCanCor**, the Hong Kong Cantonese Corpus by Luke and Wong (2015), as packaged at
    [github.com/fcbond/hkcancor](https://github.com/fcbond/hkcancor), licensed
    [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
  - **Global Voices** stories via OPUS, as above.
  - **Tatoeba** via OPUS, as above.

Changes: sentences from these sources were sampled, filtered, converted to plain text, deduplicated against huh?'s
test and tuning sets, cut into short pieces as further examples, and used as training text. The model holds no passage
of them longer than a word, only numbers and a list of words, and no source text is redistributed. The model was
trained by devuto GmbH and is licensed under the huh? Model Licence; none of the sources above endorses it. The
sources' licences, linked above, offer their texts as they are, without warranty.

The word list may include names and public social-media handles that appear in the published texts above. It
stores no other information about anyone. If one of them is yours and you want it left out, tell devuto GmbH through
the contact details at devuto.com/imprint; the next model will leave it out. devuto GmbH's privacy notice is at
devuto.com/privacy.

The sources ask to be cited as: J. Tiedemann (2012), Parallel Data, Tools and Interfaces in OPUS, LREC 2012 (Global
Voices, DGT-TM and Tatoeba through OPUS); H. Riza et al. (2016), Introduction of the Asian Language Treebank, Oriental
COCOSDA (ALT); T. Erjavec et al. (2024), Multilingual comparable corpora of parliamentary debates ParlaMint 4.1,
CLARIN.SI, http://hdl.handle.net/11356/1912; B. Haddow and F. Kirefu (2020), PMIndia – A Collection of Parallel
Corpora of Languages of India, arXiv:2001.09907; O. Kashefi (2018), MIZAN: A Large Persian-English Parallel Corpus,
arXiv:1801.02107; K. K. Luke and M. L. Y. Wong (2015), The Hong Kong Cantonese Corpus: Design and Uses, Journal of
Chinese Linguistics Monograph Series 25; L. Burchell et al. (2023), An Open Dataset and Model for Language
Identification, ACL 2023.
