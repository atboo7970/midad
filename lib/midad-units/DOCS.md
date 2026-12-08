---
midad: "0.1"
module: units_docs
imports:
  - ./units.md
---

# قاعدة الوحدات والأوعية، مكتوبة بمداد

الملف ده هو القاعدة نفسها، مش شرح ليها: كل جدول فيها بيانات مداد، وكل شرط فيها
دالة مداد، وكل مثال بيتنفّذ فعلاً على المكتبة. `midad run DOCS.md` بيطبع الجداول
ويتحقق من كل سطر فيها، فمستحيل التوثيق يفضل صح والكود يتغير.

اللي عايز ينقل القاعدة لِلغة تانية: يقرا الجداول اللي تحت، وينفّذ الأمثلة، وياخد
باله من قسم «قرارات لازم تتسايب» وقسم «اللي مداد ناقصه» في الآخر.

## المشكلة

الواحد بيقول الكمية بالإناء أو بالقطعة اللي جت فيها:

    ٤ حبات محشي فلفل     طبق ملوخية باللحمة     نص كيلو فراخ
    plate molokhia       spoon honey             ٢ كوباية شاي بلبن

وجدول الأكل بيقول حاجة تانية: كل صنف ليه وحدة واحدة بتاعته، ووزن الجرامات بتاع
الوحدة دي:

```fn
function dishes(): list {
  return [
    {"name": "ملوخية باللحمة", "unit": "طبق", "grams": 320.0},
    {"name": "مسقعة", "unit": "طبق", "grams": 250.0},
    {"name": "عسل", "unit": "ملعقة", "grams": 21.0},
    {"name": "بطاطس مقلية", "unit": "طبق", "grams": 150.0},
    {"name": "محشي فلفل", "unit": "قطعة", "grams": 90.0},
    {"name": "شاي بلبن", "unit": "كوب", "grams": 200.0},
    {"name": "شيبسي", "unit": "كيس", "grams": 50.0},
    {"name": "عيش بلدي", "unit": "رغيف", "grams": 90.0},
    {"name": "فراخ مشوية", "unit": "طبق", "grams": 350.0}
  ];
}

// صنف واحد بالاسم، عشان الأمثلة تقرا زي الجملة.
function dish(name: string): map {
  for d in dishes() {
    if (str(get(d, "name")) == name) {
      return d;
    }
  }
  return {"name": name, "unit": "", "grams": 0.0};
}
```

## التلات طبقات

    كلمة  ──تهجئة──▶  كلمة واحدة قانونية  ──عيلة──▶  عيلة
                                                      │
    العيلة بتتقارن بعيلة وحدة الصنف نفسه  ◀─────────────┘
                                                      │
    نفس العيلة   ──▶ وحدة الصنف هي اللي بتحسب   (الكمية × جرامات الصنف)
    عيلة تانية   ──▶ وزن الإناء العام هو اللي يحسب (الكمية × جرامات الإناء)

## ١. العيلات

العيلة هي اللي بيتشاركه كلمتين لما يقصدوا نفس الوحدة. ده الجدول، وكل سطر فيه
بيتأكد من المكتبة نفسها:

```fn
function families(): list {
  return [
    {"family": "plate", "words": ["طبق", "صحن", "plate", "bowl"]},
    {"family": "cup", "words": ["كوب", "كوباية", "كاس", "cup", "glass"]},
    {"family": "piece", "words": ["قطعة", "حبة", "حتة", "بيضة", "piece"]},
    {"family": "spoon", "words": ["معلقة", "معالق", "spoon"]},
    {"family": "loaf", "words": ["رغيف", "loaf"]},
    {"family": "sandwich", "words": ["ساندوتش"]},
    {"family": "slice", "words": ["شريحة"]},
    {"family": "disk", "words": ["قرص"]},
    {"family": "skewer", "words": ["سيخ"]},
    {"family": "cup_small", "words": ["فنجان"]},
    {"family": "bag", "words": ["كيس"]},
    {"family": "box", "words": ["علبة"]},
    {"family": "serving", "words": ["حصة"]}
  ];
}
```

نتيجتين في الجدول ده شكلهم غلط وهو مش غلط، ولازم أي نقل يحافظ عليهم:

- **طبق وصحن وplate وbowl عيلة واحدة**، فـ«bowl مسقعة» على صنف وحدته طبق تبقى
  وحدة الصنف، والـ٣٠٠ جم بتوع الإناء مابيدخلوش الحساب.
- **قطعة وحبة وحتة وبيضة وpiece عيلة واحدة**، فـ«٤ حبات محشي» على صنف وحدته
  قطعة تبقى أربع قطع من الصنف (٤ × ٩٠)، مش أربع قطع عامة بـ١٠٠ جم.

الكلمة اللي مش في أي عيلة تبقى عيلتها هي نفسها: `family("برطمان")` بترجع
`"برطمان"`، وكلمتين مجهولتين بيتطابقوا بس لو هما نفس الكلمة.

## ٢. المفرد والجمع

الجمع والمثنى جدول مش قاعدة صرف، لأن العربي بيكسر القواعد أكتر ما بيتبعها:

```fn
function singulars(): list {
  return [
    {"word": "طبقين", "one": "طبق"}, {"word": "صحنين", "one": "طبق"},
    {"word": "اطباق", "one": "طبق"}, {"word": "صحون", "one": "طبق"},
    {"word": "كوبين", "one": "كوب"}, {"word": "كوبايتين", "one": "كوب"},
    {"word": "كبايات", "one": "كوب"}, {"word": "اكواب", "one": "كوب"},
    {"word": "معلقتين", "one": "معلقه"}, {"word": "ملاعق", "one": "معلقه"},
    {"word": "معالق", "one": "معلقه"}, {"word": "قطعتين", "one": "قطعه"},
    {"word": "قطع", "one": "قطعه"}, {"word": "حتتين", "one": "حته"},
    {"word": "حتت", "one": "قطعه"}, {"word": "حبتين", "one": "حبه"},
    {"word": "حبات", "one": "حبه"}, {"word": "بيضتين", "one": "بيضه"},
    {"word": "شريحتين", "one": "شريحه"}, {"word": "شرايح", "one": "شريحه"},
    {"word": "رغيفين", "one": "رغيف"}, {"word": "رغفان", "one": "رغيف"},
    {"word": "ارغفه", "one": "رغيف"}, {"word": "ساندوتشين", "one": "ساندوتش"},
    {"word": "سندوتشات", "one": "ساندوتش"}, {"word": "كيسين", "one": "كيس"},
    {"word": "اكياس", "one": "كيس"}, {"word": "علبتين", "one": "علبه"},
    {"word": "علب", "one": "علبه"}, {"word": "قرصين", "one": "قرص"},
    {"word": "اقراص", "one": "قرص"}, {"word": "سيخين", "one": "سيخ"},
    {"word": "اسياخ", "one": "سيخ"}, {"word": "فنجانين", "one": "فنجان"},
    {"word": "فناجين", "one": "فنجان"},
    {"word": "plates", "one": "plate"}, {"word": "bowls", "one": "bowl"},
    {"word": "cups", "one": "cup"}, {"word": "glasses", "one": "glass"},
    {"word": "pieces", "one": "piece"}, {"word": "spoons", "one": "spoon"},
    {"word": "loaves", "one": "loaf"}, {"word": "kilos", "one": "kilo"},
    {"word": "grams", "one": "gram"}
  ];
}
```

المثنى بيقول اتنين لوحده، فبيحدد الكمية كمان. والتهجئة بتتوحّد قبل أي مقارنة:

```fn
function spellings(): list {
  return [
    {"word": "كوبايه", "one": "كوب"}, {"word": "كبايه", "one": "كوب"},
    {"word": "كاس", "one": "كوب"}, {"word": "كاسات", "one": "كوب"},
    {"word": "كيسان", "one": "كوب"}, {"word": "صحن", "one": "طبق"},
    {"word": "ملعقه", "one": "معلقه"}, {"word": "سندوتش", "one": "ساندوتش"}
  ];
}
```

## ٣. وزن الإناء العام

الأوزان دي بتتحسب **بس** لما عيلة الكلمة تختلف عن عيلة وحدة الصنف:

```fn
function weights(): list {
  return [
    {"word": "طبق", "grams": 300.0}, {"word": "كوب", "grams": 200.0},
    {"word": "معلقة", "grams": 15.0}, {"word": "مغرفة", "grams": 30.0},
    {"word": "رغيف", "grams": 90.0}, {"word": "قطعة", "grams": 100.0},
    {"word": "حبة", "grams": 100.0}, {"word": "بيضة", "grams": 55.0},
    {"word": "شريحة", "grams": 120.0}, {"word": "ساندوتش", "grams": 180.0},
    {"word": "كيس", "grams": 50.0}, {"word": "علبة", "grams": 250.0},
    {"word": "قرص", "grams": 30.0}, {"word": "سيخ", "grams": 80.0},
    {"word": "فنجان", "grams": 60.0}, {"word": "صدر", "grams": 200.0},
    {"word": "حصة", "grams": 150.0}, {"word": "شوية", "grams": 75.0},
    {"word": "وراك", "grams": 170.0},
    {"word": "plate", "grams": 300.0}, {"word": "bowl", "grams": 300.0},
    {"word": "cup", "grams": 200.0}, {"word": "glass", "grams": 200.0},
    {"word": "piece", "grams": 100.0}, {"word": "spoon", "grams": 15.0},
    {"word": "loaf", "grams": 90.0}, {"word": "kilo", "grams": 1000.0},
    {"word": "gram", "grams": 1.0}
  ];
}
```

## ٤. أرقام الكلام

```fn
function number_words(): list {
  return [
    {"word": "نص", "value": 0.5}, {"word": "نصف", "value": 0.5},
    {"word": "ربع", "value": 0.25}, {"word": "واحد", "value": 1.0},
    {"word": "اتنين", "value": 2.0}, {"word": "تلاتة", "value": 3.0},
    {"word": "اربعه", "value": 4.0}, {"word": "خمسة", "value": 5.0},
    {"word": "ستة", "value": 6.0}, {"word": "سبعة", "value": 7.0},
    {"word": "تمانية", "value": 8.0}, {"word": "تسعة", "value": 9.0},
    {"word": "عشرة", "value": 10.0},
    {"word": "half", "value": 0.5}, {"word": "quarter", "value": 0.25},
    {"word": "one", "value": 1.0}, {"word": "ten", "value": 10.0}
  ];
}
```

الأرقام بتتقرا كمان بالهندي (٠-٩) والفارسي (۰-۹) وباللاتيني، وكلهم واحد.

## ٥. الفروع: الشرط اللي بيحدد الناتج

ده الجدول اللي بيحكم كل حاجة. كل سطر فيه شرط، والناتج، والسبب اللي بيتطبع في
خانة `how`:

```fn
function branches(): list {
  return [
    {"when": "مفيش كلمة وحدة خالص", "how": "serving", "rule": "الكمية × جرامات الصنف (الكمية بقت حصص)"},
    {"when": "الكلمة جرام/جم/gram", "how": "grams", "rule": "الكمية جرامات زي ما هي"},
    {"when": "الكلمة كيلو/kilo", "how": "kilo", "rule": "الكمية × ١٠٠٠"},
    {"when": "الكلمة شوية", "how": "pinch", "rule": "٧٥ جم، ومعلوم إنها افتراض"},
    {"when": "عيلة الكلمة = عيلة وحدة الصنف", "how": "unit", "rule": "الكمية × جرامات الصنف، ووزن الإناء مابيتحسبش"},
    {"when": "عيلة تانية أو كلمة مجهولة", "how": "container", "rule": "الكمية × وزن الإناء العام، والمجهول ١٥٠ جم ومعلوم إنه افتراض"}
  ];
}

function how_of(phrase: string, dish_name: string): string {
  let d = dish(dish_name);
  let answer = units.grams(phrase, str(get(d, "unit")), float_or(str(get(d, "grams")), 0.0));
  return str(get(answer, "how"));
}

function grams_of(phrase: string, dish_name: string): float {
  let d = dish(dish_name);
  let answer = units.grams(phrase, str(get(d, "unit")), float_or(str(get(d, "grams")), 0.0));
  return float_or(str(get(answer, "grams")), -1.0);
}
```

قبل أي فرع: وزن الحصة = جرامات الصنف، ولو أقل من ١ بيبقى ١٥٠ (صنف من غير وزن
خاص بيه بيبقى حصة ١٥٠ جم). والتقريب بيحصل مرة واحدة في الآخر: الجرامات والحصص
لاتنين بيتقرّبوا لرقمين عشريين.

## ٦. الأمثلة اللي بتفرّق النقل الصح من النقل المعقول

الخمس سطور دي كانت غلط قبل ما العيلات تتوحّد. كل واحد فيهم صنف حقيقي من جدول
الأكل، وجملة قالها مستخدم، والنتيجة الغلط والصح:

```fn
function regressions(): list {
  return [
    {"phrase": "plate ملوخية باللحمة", "dish": "ملوخية باللحمة", "was": 300.0, "now": 320.0},
    {"phrase": "bowl مسقعة", "dish": "مسقعة", "was": 300.0, "now": 250.0},
    {"phrase": "spoon عسل", "dish": "عسل", "was": 15.0, "now": 21.0},
    {"phrase": "plate بطاطس مقلية", "dish": "بطاطس مقلية", "was": 300.0, "now": 150.0},
    {"phrase": "4 حبات محشي فلفل", "dish": "محشي فلفل", "was": 400.0, "now": 360.0}
  ];
}

function right_rows(): list {
  return [
    {"phrase": "طبق ملوخية باللحمة", "dish": "ملوخية باللحمة", "grams": 320.0, "how": "unit"},
    {"phrase": "٤ قطع محشي فلفل", "dish": "محشي فلفل", "grams": 360.0, "how": "unit"},
    {"phrase": "٤ حتت محشي فلفل", "dish": "محشي فلفل", "grams": 360.0, "how": "unit"},
    {"phrase": "٢ كوباية شاي بلبن", "dish": "شاي بلبن", "grams": 400.0, "how": "unit"},
    {"phrase": "٣ معالق عسل", "dish": "عسل", "grams": 63.0, "how": "unit"},
    {"phrase": "نص كيلو فراخ مشوية", "dish": "فراخ مشوية", "grams": 500.0, "how": "kilo"},
    {"phrase": "١٠٠ جرام ملوخية باللحمة", "dish": "ملوخية باللحمة", "grams": 100.0, "how": "grams"},
    {"phrase": "٢ رغيف عيش بلدي", "dish": "عيش بلدي", "grams": 180.0, "how": "unit"},
    {"phrase": "طبقين ملوخية باللحمة", "dish": "ملوخية باللحمة", "grams": 640.0, "how": "unit"},
    {"phrase": "٢ كوباية شيبسي", "dish": "شيبسي", "grams": 400.0, "how": "container"}
  ];
}
```

السطر الأخير هو العكس اللي بيحكم القاعدة: كوباية من صنف بيتقاس بالكيس مش وحدة
الصنف، فـ٢٠٠ جم بتوع الكوباية بيتحولوا من خلال حصة الـ٥٠ جم، ويطلعوا ٨ حصص
(٤٠٠ جم).

## ٧. قرارات لازم تتسايب في أي نقل

```fn
function decisions(): list {
  return [
    {"decision": "وحدة الصنف بتكسب عند تطابق العيلة، قبل أي وزن", "why": "الضرب في وزن الإناء وبعدين تصليحه هو أصل الخمس إجابات الغلط"},
    {"decision": "المقارنة بين عيلات مش بين كلمات", "why": "كده أي تهجئة جديدة بتبقى سطر في الجدول، مش فرع جديد في الكود"},
    {"decision": "المجهول مش صفر", "why": "كلمة إناء مجهولة بترجع مجهولة، والتحويل بيستخدم ١٥٠ جم وبيقول إنه افترض؛ اللي يعتبرها صفر هيرجع صفر أو يقسم على صفر"},
    {"decision": "الكمية الافتراضية ١ ومعلومة", "why": "«شوية سكر» شوية واحدة، و«برطمان مربى» حصة واحدة، والاتنين عليهم علامة افتراض"},
    {"decision": "صنف من غير وزن حصته ١٥٠ جم", "why": "ده الافتراض بتاع التطبيق، وبيتحسب قبل أي فرع فهو بيحدد الحصص كمان"},
    {"decision": "التقريب مرة واحدة في الآخر", "why": "الجرامات والحصص بس، مش المدخلات"}
  ];
}
```

## ٨. اللي مداد ناقصه

الملف ده مكتوب بمداد بالكامل، ودي الحاجات اللي مداد ماكانش عنده وأنا محتاجها
عشان التوثيق يبقى أقوى. كل واحدة مكتوبة كسطر بمداد، وفيها اللي كان هيبقى ممكن:

```fn
function gaps(): list {
  return [
    {
    "need": "جدول بيتطبع من بيانات",
    "why": "كل الجداول فوق بيانات مداد، بس مداد مابيعرفش يطبعها Markdown تاني، فأنا باطبعها نص مسطر بأعمدة مش مضبوطة (مفيش pad ولا محاذاة)",
    "would_allow": "أداة `table(rows, columns)` بترجع Markdown، فيبقى الجدول في الملف هو نفسه اللي بيتطبع"
    },
    {
    "need": "وصف للدالة جوه اللغة",
    "why": "مفيش طريقة تربط شرح أو مدخلات ومخرجات بدالة تعريف، فجدول الـAPI فوق مكتوب بإيدي وممكن يفرق عن الكود",
    "would_allow": "تعليق موثّق (`///`) أو `doc:` جوه `fn`، و`spec` بيقراه، فالتوثيق يبقى مقروء من الأداة"
    },
    {
    "need": "assert / panic",
    "why": "الأمثلة بتتحقق وبتطبع عدد الغلطات، والفشل بيبان بكود خروج من سكربت شل حواليه؛ اللغة نفسها ماعندهاش `assert`",
    "would_allow": "`assert(شرط, رسالة)` بترمي خطأ فيه span، فيبقى الملف الواحد هو التوثيق والاختبار"
    },
    {
    "need": "أسماء عربي للدوال",
    "why": "أسماء الدوال لازم ASCII، فأسماء القواعد بالعربي موجودة كمفاتيح نصوص مش كأسماء دوال",
    "would_allow": "معرّفات بمدى Unicode، فدالة اسمها `عيلة` تبقى زي `family` بالظبط"
    },
    {
    "need": "سجلات (records) مش maps",
    "why": "كل سطر في الجداول فوق map بمفاتيح نصوص، فمفيش تحقق إن السطر فيه `when` و`how` و`rule` ولا نوع لكل واحد",
    "would_allow": "`interface` متحققة فعلاً (مكتوب في SPEC إنها مسجلة مش محلولة)، فيبقى الجدول الناقص سطر مشكلة في الـcheck"
    },
    {
    "need": "طباعة مضبوطة",
    "why": "مفيش `pad` ولا تنسيق أرقام، فالأعمدة بتطلع مش مستوية والأرقام بتطلع بكسور مختلفة",
    "would_allow": "`pad(s, n)` و`format(x, decimals)`، فيبقى `midad run DOCS.md` يطبع جداول تنفع تتقرا"
    }
  ];
}
```

## ٩. اللي المكتبة مش بتعمله

```fn
function not_ours(): list {
  return [
    {"not": "تعرف أصناف", "why": "بتاخد وحدة الصنف وجراماته كمدخلات، فالجدول يفضل شغل الجدول"},
    {"not": "تفهم جملة كاملة", "why": "كلمات الوجبة والنفي والأفعال مش شغلها، والجملة اللي مش فاهماها بتسيب الوحدة فاضية بدل ما تخمّن"},
    {"not": "تحوّل سعرات", "why": "اللي بيستدعي بيضرب في سعراته لكل جرام؛ الخمس رجريشنز موجودين أصلاً لأن السعرات اتضربت في الجرامات الغلط"},
    {"not": "تغطي كل وحدات العربي", "why": "الجداول هي جداول التطبيق زايد «كاس»؛ الكلمة الناقصة سطر في الجدول مش تغيير في الكود"}
  ];
}
```

## ١٠. التشغيل: الجداول بتتحقق من المكتبة

```exec
print("قاعدة الوحدات والأوعية — التحقق من التوثيق نفسه");
let fails = 0;

// العيلات: كل كلمة في الجدول لازم ترجع عيلتها.
for row in families() {
  let want = str(get(row, "family"));
  for word in get(row, "words") {
    let got = units.family(str(word));
    if (got != want) {
      print("FAIL عيلة " + str(word) + ": " + got + " مش " + want);
      fails = fails + 1;
    }
  }
}
print("عيلات: " + str(len(families())) + " عيلة، والكلمات كلها رجعت لعيلتها");

// المفرد والجمع.
for row in singulars() {
  let got = units.unit_key(str(get(row, "word")));
  if (got != str(get(row, "one"))) {
    print("FAIL مفرد " + str(get(row, "word")) + ": " + got);
    fails = fails + 1;
  }
}
print("مفرد وجمع: " + str(len(singulars())) + " سطر");

// التهجئة.
for row in spellings() {
  let got = units.unit_key(str(get(row, "word")));
  if (got != str(get(row, "one"))) {
    print("FAIL تهجئة " + str(get(row, "word")) + ": " + got);
    fails = fails + 1;
  }
}
print("تهجئة: " + str(len(spellings())) + " سطر");

// أوزان الأواني.
for row in weights() {
  let got = units.container_grams(str(get(row, "word")));
  let want = float_or(str(get(row, "grams")), -1.0);
  if (got != want) {
    print("FAIL وزن " + str(get(row, "word")) + ": " + str(got) + " مش " + str(want));
    fails = fails + 1;
  }
}
print("أوزان: " + str(len(weights())) + " إناء");

// أرقام الكلام.
for row in number_words() {
  let got = units.number_of(str(get(row, "word")));
  let want = float_or(str(get(row, "value")), -1.0);
  if (got != want) {
    print("FAIL رقم " + str(get(row, "word")) + ": " + str(got));
    fails = fails + 1;
  }
}
print("أرقام: " + str(len(number_words())) + " كلمة");

// الخمس اللي كانوا غلط: النتيجة الصح، وخانة how لازم تكون unit.
for row in regressions() {
  let phrase = str(get(row, "phrase"));
  let want = float_or(str(get(row, "now")), -1.0);
  let got = grams_of(phrase, str(get(row, "dish")));
  let how = how_of(phrase, str(get(row, "dish")));
  if (got != want or how != "unit") {
    print("FAIL رجريشن " + phrase + ": " + str(got) + " جم / " + how);
    fails = fails + 1;
  } else {
    print("صح  " + phrase + " = " + str(got) + " جم، وكانت " + str(get(row, "was")));
  }
}

// الحالات اللي كانت صح، بالفروع بتاعتها.
for row in right_rows() {
  let phrase = str(get(row, "phrase"));
  let got = grams_of(phrase, str(get(row, "dish")));
  let how = how_of(phrase, str(get(row, "dish")));
  let want = float_or(str(get(row, "grams")), -1.0);
  if (got != want or how != str(get(row, "how"))) {
    print("FAIL " + phrase + ": " + str(got) + " جم / " + how + "، والمطلوب " + str(want) + " / " + str(get(row, "how")));
    fails = fails + 1;
  } else {
    print("صح  " + phrase + " = " + str(got) + " جم، الفرع " + how);
  }
}

print("");
print("فروع القاعدة: " + str(len(branches())) + " فرع");
print("failures: " + str(fails));
```
