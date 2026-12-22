# huh?'s licences: questions and answers

huh? comes under two licences of its own. The source code is under the [Apache License 2.0](../LICENSE-APACHE). The
language model, which every build and package carries, is under the [huh? Model Licence 1.0](../LICENSE-MODEL). Both
apply together, and the writing-system table from franc is under the MIT License ([NOTICE](../NOTICE)). This page answers the questions people ask most, with the section of the model licence each answer rests
on. It explains the licence and does not replace it: where the two differ, the licence decides.

**The model licence is not an open-source licence.** It lets you use the model and ship it unchanged, also
commercially, but not change it. So a policy that allows only open-source licences sends huh? to a manual review,
and projects whose rules require open-source licences (such as Apache Software Foundation projects) cannot bundle it.

## What is allowed and what is not

| You want to | Allowed? | Section |
| --- | --- | --- |
| Use huh? in a paid web service or SaaS | Yes, when identifying languages is one feature among others and is not charged for on its own. No notice is needed while the model stays on servers only you control | 2a, 2c, 3c |
| Ship huh? inside an on-premises product, a container image or an installer, also a paid one | Yes, with the licence files (below), when the product's main use is not identifying languages | 2b, 3c |
| Serve huh? to browsers from a web page | Yes. Each visitor's browser gets a copy, so the page carries the licence files (below), for example on a licences page or in its source | 2 |
| Bundle it with webpack, esbuild or another bundler, compress it, or run it in another JavaScript or WebAssembly runtime | Yes, as long as exactly the same model bytes come back | 2 |
| Consider only some languages (`only`, `ignore`) | Yes. That is not a change to the model | 2 |
| Load the model file into fastText or another program to run or test it | Yes. Using the numbers it computes inside (such as its word vectors) in another model is not allowed | 2a, 3a, 3b |
| Use huh?'s answers to sort or filter your own text, also text that then trains your translation or chat model | Yes | 3b |
| Feed huh?'s answers into another model or program as an input, with huh? running next to it | Yes. Training a model on them to identify languages without huh?, or to imitate huh?, is not allowed | 3a, 3b |
| Store huh?'s answers and use them again | Yes | 3b |
| Publish comparisons of huh? with other tools | Yes | 3b |
| Let your customers pass your product on to their customers | Yes. Each of them gets the licence directly from devuto GmbH, and their licence does not end with yours | 2, 7 |
| Change, retrain, fine-tune, prune, re-quantise, distil or convert the model | No | 3a |
| Train or tune another language identifier on huh?'s answers, or on text sorted by them | No | 3b |
| Charge, in money or anything else, for huh? itself, a wrapper of it, a rebuild of its packages, or an app or API whose main use is identifying languages | No | 3c |
| Charge for support or other work around huh? | Yes, as long as paying is not a condition of getting the model | 3c |
| Put the bare model file on a model-sharing site whose terms let users change uploads | No | 3d |
| Publish your own package named huh? or huhlang, or something like it | No | 5 |
| Change the source code | Yes, under the Apache License 2.0, as long as the model stays unchanged | 1, 3a |

## Questions

**Do I have to tell devuto GmbH that I use huh?, or sign anything?** No. Using, copying or distributing the model
accepts its licence (section 1).

**What are "the licence files"?** LICENSE-APACHE, LICENSE-MODEL, NOTICE, THIRD-PARTY-LICENSES and ATTRIBUTION.md.
Every package carries them. When you give huh? to others, put them where your product lists its licence notices,
such as an "Acknowledgements" screen, a licences page or a licences file. For LICENSE-MODEL, NOTICE and
ATTRIBUTION.md a link to the version devuto GmbH published with your copy is enough (section 2); the Apache License
2.0 and the licences in THIRD-PARTY-LICENSES ask for a copy of their text. You may change the layout, not the
content.

**Who owns huh?'s answers?** devuto GmbH claims no rights in them. The limits on training other language identifiers
still apply to how you use them (section 5).

**I gave many of huh?'s answers to others. Anything to do?** If you pass them on in bulk, as a service or with text
you publish, tell the people who receive them that huh?'s licence does not allow using them to train a language
identifier (section 3b).

**What happens if I break the licence by accident?** The licence ends, and comes back by itself if you end the
breach within 30 days after you learn of it and stop using, and giving others, anything you made by it (section 7).

**Is there a warranty?** No. huh? is free and comes as it is; its answers are machine output and can be wrong.
devuto GmbH's liability is in section 6.

**Which law applies?** German law. A consumer also keeps the protection of the mandatory law of the country where
they live (section 8).

**A question this page does not answer?** Open an [issue](../../../issues/new/choose) with the feedback form. devuto
GmbH reads them, but does not give legal advice.
