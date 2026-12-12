/// One bundled emoji or symbol, searchable by its English name and keywords.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Emoji {
    pub glyph: &'static str,
    pub name: &'static str,
    pub keywords: &'static str,
}

/// A curated English table of emojis and symbols (arrows, marks, shapes).
/// It ships with the source, so search never touches the network.
#[rustfmt::skip]
pub static EMOJIS: &[Emoji] = &[
    Emoji { glyph: "❤️", name: "red heart", keywords: "heart love" },
    Emoji { glyph: "💔", name: "broken heart", keywords: "heart broken breakup sad" },
    Emoji { glyph: "💘", name: "heart with arrow", keywords: "heart arrow cupid love" },
    Emoji { glyph: "💝", name: "heart with ribbon", keywords: "heart ribbon gift love" },
    Emoji { glyph: "💖", name: "sparkling heart", keywords: "heart sparkle love" },
    Emoji { glyph: "💗", name: "growing heart", keywords: "heart love" },
    Emoji { glyph: "💓", name: "beating heart", keywords: "heart beat love" },
    Emoji { glyph: "💞", name: "revolving hearts", keywords: "hearts love" },
    Emoji { glyph: "💕", name: "two hearts", keywords: "hearts love" },
    Emoji { glyph: "💟", name: "heart decoration", keywords: "heart decoration" },
    Emoji { glyph: "❣️", name: "heart exclamation", keywords: "heart exclamation" },
    Emoji { glyph: "🩷", name: "pink heart", keywords: "heart pink" },
    Emoji { glyph: "💛", name: "yellow heart", keywords: "heart yellow" },
    Emoji { glyph: "💚", name: "green heart", keywords: "heart green" },
    Emoji { glyph: "💙", name: "blue heart", keywords: "heart blue" },
    Emoji { glyph: "💜", name: "purple heart", keywords: "heart purple" },
    Emoji { glyph: "🤎", name: "brown heart", keywords: "heart brown" },
    Emoji { glyph: "🖤", name: "black heart", keywords: "heart black" },
    Emoji { glyph: "🤍", name: "white heart", keywords: "heart white" },
    Emoji { glyph: "😍", name: "smiling face with heart eyes", keywords: "heart eyes love smile" },
    Emoji { glyph: "🥰", name: "smiling face with hearts", keywords: "love hearts smile" },
    Emoji { glyph: "😘", name: "face blowing a kiss", keywords: "kiss love" },
    Emoji { glyph: "💋", name: "kiss mark", keywords: "kiss lips love" },
    Emoji { glyph: "😀", name: "grinning face", keywords: "smile happy grin" },
    Emoji { glyph: "😃", name: "grinning face with big eyes", keywords: "smile happy" },
    Emoji { glyph: "😄", name: "grinning face with smiling eyes", keywords: "smile happy" },
    Emoji { glyph: "😁", name: "beaming face with smiling eyes", keywords: "smile grin" },
    Emoji { glyph: "😆", name: "grinning squinting face", keywords: "smile laugh" },
    Emoji { glyph: "😅", name: "grinning face with sweat", keywords: "smile sweat" },
    Emoji { glyph: "🤣", name: "rolling on the floor laughing", keywords: "laugh lol" },
    Emoji { glyph: "😂", name: "face with tears of joy", keywords: "laugh cry lol" },
    Emoji { glyph: "🙂", name: "slightly smiling face", keywords: "smile" },
    Emoji { glyph: "🙃", name: "upside down face", keywords: "silly" },
    Emoji { glyph: "😉", name: "winking face", keywords: "wink" },
    Emoji { glyph: "😊", name: "smiling face with smiling eyes", keywords: "smile happy" },
    Emoji { glyph: "😇", name: "smiling face with halo", keywords: "angel" },
    Emoji { glyph: "🤩", name: "star struck", keywords: "star wow" },
    Emoji { glyph: "😗", name: "kissing face", keywords: "kiss" },
    Emoji { glyph: "😚", name: "kissing face with closed eyes", keywords: "kiss" },
    Emoji { glyph: "😙", name: "kissing face with smiling eyes", keywords: "kiss" },
    Emoji { glyph: "😋", name: "face savoring food", keywords: "yummy tasty" },
    Emoji { glyph: "😛", name: "face with tongue", keywords: "tongue" },
    Emoji { glyph: "😜", name: "winking face with tongue", keywords: "tongue wink" },
    Emoji { glyph: "🤪", name: "zany face", keywords: "crazy silly" },
    Emoji { glyph: "😝", name: "squinting face with tongue", keywords: "tongue" },
    Emoji { glyph: "🤑", name: "money mouth face", keywords: "money rich" },
    Emoji { glyph: "🤗", name: "hugging face", keywords: "hug" },
    Emoji { glyph: "🤭", name: "face with hand over mouth", keywords: "oops" },
    Emoji { glyph: "🤔", name: "thinking face", keywords: "think" },
    Emoji { glyph: "🤐", name: "zipper mouth face", keywords: "quiet" },
    Emoji { glyph: "🤨", name: "face with raised eyebrow", keywords: "skeptical" },
    Emoji { glyph: "😐", name: "neutral face", keywords: "neutral" },
    Emoji { glyph: "😑", name: "expressionless face", keywords: "blank" },
    Emoji { glyph: "😶", name: "face without mouth", keywords: "silent" },
    Emoji { glyph: "😏", name: "smirking face", keywords: "smirk" },
    Emoji { glyph: "😒", name: "unamused face", keywords: "meh" },
    Emoji { glyph: "🙄", name: "face with rolling eyes", keywords: "eye roll" },
    Emoji { glyph: "😬", name: "grimacing face", keywords: "grimace" },
    Emoji { glyph: "🤥", name: "lying face", keywords: "lie" },
    Emoji { glyph: "😌", name: "relieved face", keywords: "relieved" },
    Emoji { glyph: "😔", name: "pensive face", keywords: "sad" },
    Emoji { glyph: "😪", name: "sleepy face", keywords: "sleep" },
    Emoji { glyph: "🤤", name: "drooling face", keywords: "drool" },
    Emoji { glyph: "😴", name: "sleeping face", keywords: "sleep" },
    Emoji { glyph: "😷", name: "face with medical mask", keywords: "mask sick" },
    Emoji { glyph: "🤒", name: "face with thermometer", keywords: "sick fever" },
    Emoji { glyph: "🤕", name: "face with head bandage", keywords: "hurt" },
    Emoji { glyph: "🤢", name: "nauseated face", keywords: "sick" },
    Emoji { glyph: "🤮", name: "face vomiting", keywords: "vomit sick" },
    Emoji { glyph: "🤧", name: "sneezing face", keywords: "sneeze" },
    Emoji { glyph: "🥵", name: "hot face", keywords: "hot" },
    Emoji { glyph: "🥶", name: "cold face", keywords: "cold" },
    Emoji { glyph: "🥴", name: "woozy face", keywords: "drunk" },
    Emoji { glyph: "😵", name: "dizzy face", keywords: "dizzy" },
    Emoji { glyph: "🤯", name: "exploding head", keywords: "mind blown" },
    Emoji { glyph: "🤠", name: "cowboy hat face", keywords: "cowboy" },
    Emoji { glyph: "🥳", name: "partying face", keywords: "party celebrate" },
    Emoji { glyph: "😎", name: "smiling face with sunglasses", keywords: "cool" },
    Emoji { glyph: "🤓", name: "nerd face", keywords: "nerd" },
    Emoji { glyph: "🧐", name: "face with monocle", keywords: "monocle" },
    Emoji { glyph: "😕", name: "confused face", keywords: "confused" },
    Emoji { glyph: "😟", name: "worried face", keywords: "worry" },
    Emoji { glyph: "🙁", name: "slightly frowning face", keywords: "sad frown" },
    Emoji { glyph: "☹️", name: "frowning face", keywords: "sad frown" },
    Emoji { glyph: "😮", name: "face with open mouth", keywords: "surprise" },
    Emoji { glyph: "😯", name: "hushed face", keywords: "surprise" },
    Emoji { glyph: "😲", name: "astonished face", keywords: "surprise" },
    Emoji { glyph: "😳", name: "flushed face", keywords: "blush" },
    Emoji { glyph: "🥺", name: "pleading face", keywords: "please" },
    Emoji { glyph: "😦", name: "frowning face with open mouth", keywords: "frown" },
    Emoji { glyph: "😧", name: "anguished face", keywords: "anguish" },
    Emoji { glyph: "😨", name: "fearful face", keywords: "fear" },
    Emoji { glyph: "😰", name: "anxious face with sweat", keywords: "anxious" },
    Emoji { glyph: "😥", name: "sad but relieved face", keywords: "sad" },
    Emoji { glyph: "😢", name: "crying face", keywords: "cry sad" },
    Emoji { glyph: "😭", name: "loudly crying face", keywords: "cry sad" },
    Emoji { glyph: "😱", name: "face screaming in fear", keywords: "scream fear" },
    Emoji { glyph: "😖", name: "confounded face", keywords: "confused" },
    Emoji { glyph: "😣", name: "persevering face", keywords: "struggle" },
    Emoji { glyph: "😞", name: "disappointed face", keywords: "sad" },
    Emoji { glyph: "😓", name: "downcast face with sweat", keywords: "sweat" },
    Emoji { glyph: "😩", name: "weary face", keywords: "tired" },
    Emoji { glyph: "😫", name: "tired face", keywords: "tired" },
    Emoji { glyph: "🥱", name: "yawning face", keywords: "yawn tired" },
    Emoji { glyph: "😤", name: "face with steam from nose", keywords: "angry" },
    Emoji { glyph: "😡", name: "pouting face", keywords: "angry red" },
    Emoji { glyph: "😠", name: "angry face", keywords: "angry" },
    Emoji { glyph: "🤬", name: "face with symbols on mouth", keywords: "swear angry" },
    Emoji { glyph: "😈", name: "smiling face with horns", keywords: "devil" },
    Emoji { glyph: "👿", name: "angry face with horns", keywords: "devil" },
    Emoji { glyph: "💀", name: "skull", keywords: "dead" },
    Emoji { glyph: "☠️", name: "skull and crossbones", keywords: "dead poison" },
    Emoji { glyph: "💩", name: "pile of poo", keywords: "poop" },
    Emoji { glyph: "🤡", name: "clown face", keywords: "clown" },
    Emoji { glyph: "👹", name: "ogre", keywords: "monster" },
    Emoji { glyph: "👺", name: "goblin", keywords: "monster" },
    Emoji { glyph: "👻", name: "ghost", keywords: "boo" },
    Emoji { glyph: "👽", name: "alien", keywords: "ufo" },
    Emoji { glyph: "🤖", name: "robot", keywords: "bot" },
    Emoji { glyph: "👋", name: "waving hand", keywords: "hello wave hi" },
    Emoji { glyph: "🤚", name: "raised back of hand", keywords: "hand" },
    Emoji { glyph: "🖐️", name: "hand with fingers splayed", keywords: "hand" },
    Emoji { glyph: "✋", name: "raised hand", keywords: "stop hand" },
    Emoji { glyph: "🖖", name: "vulcan salute", keywords: "spock" },
    Emoji { glyph: "👌", name: "ok hand", keywords: "okay" },
    Emoji { glyph: "🤌", name: "pinched fingers", keywords: "italian" },
    Emoji { glyph: "🤏", name: "pinching hand", keywords: "small" },
    Emoji { glyph: "✌️", name: "victory hand", keywords: "peace" },
    Emoji { glyph: "🤞", name: "crossed fingers", keywords: "luck" },
    Emoji { glyph: "🤟", name: "love you gesture", keywords: "love" },
    Emoji { glyph: "🤘", name: "sign of the horns", keywords: "rock" },
    Emoji { glyph: "👈", name: "pointing left", keywords: "point left" },
    Emoji { glyph: "👉", name: "pointing right", keywords: "point right" },
    Emoji { glyph: "👆", name: "pointing up", keywords: "point up" },
    Emoji { glyph: "👇", name: "pointing down", keywords: "point down" },
    Emoji { glyph: "☝️", name: "index pointing up", keywords: "point up" },
    Emoji { glyph: "👍", name: "thumbs up", keywords: "like good yes" },
    Emoji { glyph: "👎", name: "thumbs down", keywords: "dislike bad no" },
    Emoji { glyph: "👊", name: "fist", keywords: "punch" },
    Emoji { glyph: "✊", name: "raised fist", keywords: "power" },
    Emoji { glyph: "🤛", name: "left facing fist", keywords: "fist" },
    Emoji { glyph: "🤜", name: "right facing fist", keywords: "fist" },
    Emoji { glyph: "👏", name: "clapping hands", keywords: "applause clap" },
    Emoji { glyph: "🙌", name: "raising hands", keywords: "hooray" },
    Emoji { glyph: "👐", name: "open hands", keywords: "hands" },
    Emoji { glyph: "🤲", name: "palms up together", keywords: "pray" },
    Emoji { glyph: "🤝", name: "handshake", keywords: "deal" },
    Emoji { glyph: "🙏", name: "folded hands", keywords: "please thanks pray" },
    Emoji { glyph: "💪", name: "flexed biceps", keywords: "strong muscle" },
    Emoji { glyph: "🦾", name: "mechanical arm", keywords: "robot" },
    Emoji { glyph: "🦿", name: "mechanical leg", keywords: "robot" },
    Emoji { glyph: "🦵", name: "leg", keywords: "leg" },
    Emoji { glyph: "🦶", name: "foot", keywords: "foot" },
    Emoji { glyph: "👂", name: "ear", keywords: "hear" },
    Emoji { glyph: "👃", name: "nose", keywords: "smell" },
    Emoji { glyph: "👀", name: "eyes", keywords: "look see" },
    Emoji { glyph: "👁️", name: "eye", keywords: "see" },
    Emoji { glyph: "🧠", name: "brain", keywords: "mind" },
    Emoji { glyph: "🫀", name: "anatomical heart", keywords: "heart organ" },
    Emoji { glyph: "🦷", name: "tooth", keywords: "dentist" },
    Emoji { glyph: "🦴", name: "bone", keywords: "bone" },
    Emoji { glyph: "👶", name: "baby", keywords: "child" },
    Emoji { glyph: "🧒", name: "child", keywords: "kid" },
    Emoji { glyph: "👦", name: "boy", keywords: "kid" },
    Emoji { glyph: "👧", name: "girl", keywords: "kid" },
    Emoji { glyph: "🧑", name: "person", keywords: "human" },
    Emoji { glyph: "👨", name: "man", keywords: "human" },
    Emoji { glyph: "👩", name: "woman", keywords: "human" },
    Emoji { glyph: "🧓", name: "older person", keywords: "old" },
    Emoji { glyph: "👴", name: "older man", keywords: "old" },
    Emoji { glyph: "👵", name: "older woman", keywords: "old" },
    Emoji { glyph: "🐶", name: "dog face", keywords: "dog puppy" },
    Emoji { glyph: "🐱", name: "cat face", keywords: "cat kitten" },
    Emoji { glyph: "🐭", name: "mouse face", keywords: "mouse" },
    Emoji { glyph: "🐹", name: "hamster", keywords: "hamster" },
    Emoji { glyph: "🐰", name: "rabbit face", keywords: "rabbit bunny" },
    Emoji { glyph: "🦊", name: "fox", keywords: "fox" },
    Emoji { glyph: "🐻", name: "bear", keywords: "bear" },
    Emoji { glyph: "🐼", name: "panda", keywords: "panda" },
    Emoji { glyph: "🐨", name: "koala", keywords: "koala" },
    Emoji { glyph: "🐯", name: "tiger face", keywords: "tiger" },
    Emoji { glyph: "🦁", name: "lion", keywords: "lion" },
    Emoji { glyph: "🐮", name: "cow face", keywords: "cow" },
    Emoji { glyph: "🐷", name: "pig face", keywords: "pig" },
    Emoji { glyph: "🐸", name: "frog", keywords: "frog" },
    Emoji { glyph: "🐵", name: "monkey face", keywords: "monkey" },
    Emoji { glyph: "🐔", name: "chicken", keywords: "chicken" },
    Emoji { glyph: "🐧", name: "penguin", keywords: "penguin" },
    Emoji { glyph: "🐦", name: "bird", keywords: "bird" },
    Emoji { glyph: "🦅", name: "eagle", keywords: "eagle" },
    Emoji { glyph: "🦉", name: "owl", keywords: "owl" },
    Emoji { glyph: "🐛", name: "bug", keywords: "bug insect" },
    Emoji { glyph: "🦋", name: "butterfly", keywords: "butterfly" },
    Emoji { glyph: "🐝", name: "bee", keywords: "bee honey" },
    Emoji { glyph: "🐟", name: "fish", keywords: "fish" },
    Emoji { glyph: "🐙", name: "octopus", keywords: "octopus" },
    Emoji { glyph: "🐬", name: "dolphin", keywords: "dolphin" },
    Emoji { glyph: "🐳", name: "whale", keywords: "whale" },
    Emoji { glyph: "☀️", name: "sun", keywords: "sunny" },
    Emoji { glyph: "🌙", name: "crescent moon", keywords: "moon night" },
    Emoji { glyph: "⭐", name: "star", keywords: "star" },
    Emoji { glyph: "🌟", name: "glowing star", keywords: "star shine" },
    Emoji { glyph: "✨", name: "sparkles", keywords: "sparkle magic" },
    Emoji { glyph: "⚡", name: "lightning", keywords: "electric bolt" },
    Emoji { glyph: "🔥", name: "fire", keywords: "flame hot" },
    Emoji { glyph: "💧", name: "droplet", keywords: "water drop" },
    Emoji { glyph: "🌈", name: "rainbow", keywords: "rainbow" },
    Emoji { glyph: "❄️", name: "snowflake", keywords: "snow cold" },
    Emoji { glyph: "☂️", name: "umbrella", keywords: "rain" },
    Emoji { glyph: "🌍", name: "globe", keywords: "earth world" },
    Emoji { glyph: "🍎", name: "red apple", keywords: "apple fruit" },
    Emoji { glyph: "🍊", name: "tangerine", keywords: "orange fruit" },
    Emoji { glyph: "🍋", name: "lemon", keywords: "lemon fruit" },
    Emoji { glyph: "🍌", name: "banana", keywords: "banana fruit" },
    Emoji { glyph: "🍉", name: "watermelon", keywords: "watermelon fruit" },
    Emoji { glyph: "🍇", name: "grapes", keywords: "grape fruit" },
    Emoji { glyph: "🍓", name: "strawberry", keywords: "strawberry fruit" },
    Emoji { glyph: "🍒", name: "cherries", keywords: "cherry fruit" },
    Emoji { glyph: "🍑", name: "peach", keywords: "peach fruit" },
    Emoji { glyph: "🍍", name: "pineapple", keywords: "pineapple fruit" },
    Emoji { glyph: "🥥", name: "coconut", keywords: "coconut" },
    Emoji { glyph: "🥝", name: "kiwi fruit", keywords: "kiwi" },
    Emoji { glyph: "🍅", name: "tomato", keywords: "tomato vegetable" },
    Emoji { glyph: "🥑", name: "avocado", keywords: "avocado" },
    Emoji { glyph: "🍆", name: "eggplant", keywords: "eggplant vegetable" },
    Emoji { glyph: "🥕", name: "carrot", keywords: "carrot vegetable" },
    Emoji { glyph: "🌽", name: "ear of corn", keywords: "corn" },
    Emoji { glyph: "🍞", name: "bread", keywords: "bread" },
    Emoji { glyph: "🧀", name: "cheese wedge", keywords: "cheese" },
    Emoji { glyph: "🍕", name: "pizza", keywords: "pizza" },
    Emoji { glyph: "🍔", name: "hamburger", keywords: "burger" },
    Emoji { glyph: "🍟", name: "french fries", keywords: "fries" },
    Emoji { glyph: "🍳", name: "cooking", keywords: "egg pan" },
    Emoji { glyph: "☕", name: "hot beverage", keywords: "coffee tea" },
    Emoji { glyph: "🍵", name: "teacup without handle", keywords: "tea" },
    Emoji { glyph: "🍺", name: "beer mug", keywords: "beer" },
    Emoji { glyph: "🍷", name: "wine glass", keywords: "wine" },
    Emoji { glyph: "🥤", name: "cup with straw", keywords: "drink soda" },
    Emoji { glyph: "🍫", name: "chocolate bar", keywords: "chocolate" },
    Emoji { glyph: "🍰", name: "shortcake", keywords: "cake dessert" },
    Emoji { glyph: "🎂", name: "birthday cake", keywords: "cake birthday" },
    Emoji { glyph: "🚀", name: "rocket", keywords: "space launch" },
    Emoji { glyph: "✈️", name: "airplane", keywords: "plane travel" },
    Emoji { glyph: "🚗", name: "car", keywords: "car auto" },
    Emoji { glyph: "🚲", name: "bicycle", keywords: "bike" },
    Emoji { glyph: "🔧", name: "wrench", keywords: "tool fix" },
    Emoji { glyph: "🔨", name: "hammer", keywords: "tool" },
    Emoji { glyph: "⚙️", name: "gear", keywords: "settings tool" },
    Emoji { glyph: "🔑", name: "key", keywords: "key" },
    Emoji { glyph: "🔒", name: "locked", keywords: "lock secure" },
    Emoji { glyph: "🔓", name: "unlocked", keywords: "unlock" },
    Emoji { glyph: "💡", name: "light bulb", keywords: "idea" },
    Emoji { glyph: "📌", name: "pushpin", keywords: "pin" },
    Emoji { glyph: "📎", name: "paperclip", keywords: "clip" },
    Emoji { glyph: "✂️", name: "scissors", keywords: "cut" },
    Emoji { glyph: "✏️", name: "pencil", keywords: "write" },
    Emoji { glyph: "📝", name: "memo", keywords: "note write" },
    Emoji { glyph: "📚", name: "books", keywords: "book" },
    Emoji { glyph: "📖", name: "open book", keywords: "book read" },
    Emoji { glyph: "📅", name: "calendar", keywords: "date" },
    Emoji { glyph: "⏰", name: "alarm clock", keywords: "clock time" },
    Emoji { glyph: "⌛", name: "hourglass", keywords: "time" },
    Emoji { glyph: "⏳", name: "hourglass with flowing sand", keywords: "time" },
    Emoji { glyph: "🔔", name: "bell", keywords: "notification" },
    Emoji { glyph: "🔕", name: "bell with slash", keywords: "mute" },
    Emoji { glyph: "🎵", name: "musical note", keywords: "music" },
    Emoji { glyph: "🎶", name: "musical notes", keywords: "music" },
    Emoji { glyph: "🎉", name: "party popper", keywords: "party celebrate" },
    Emoji { glyph: "🎊", name: "confetti ball", keywords: "party celebrate" },
    Emoji { glyph: "🎁", name: "gift", keywords: "present" },
    Emoji { glyph: "🏆", name: "trophy", keywords: "win award" },
    Emoji { glyph: "🥇", name: "first place medal", keywords: "gold medal" },
    Emoji { glyph: "💰", name: "money bag", keywords: "money" },
    Emoji { glyph: "💳", name: "credit card", keywords: "card pay" },
    Emoji { glyph: "📦", name: "package", keywords: "box" },
    Emoji { glyph: "📱", name: "mobile phone", keywords: "phone" },
    Emoji { glyph: "💻", name: "laptop", keywords: "computer" },
    Emoji { glyph: "🖥️", name: "desktop computer", keywords: "computer" },
    Emoji { glyph: "⌨️", name: "keyboard", keywords: "keyboard" },
    Emoji { glyph: "🖱️", name: "computer mouse", keywords: "mouse" },
    Emoji { glyph: "💾", name: "floppy disk", keywords: "save disk" },
    Emoji { glyph: "📷", name: "camera", keywords: "photo" },
    Emoji { glyph: "🔍", name: "magnifying glass", keywords: "search find" },
    Emoji { glyph: "🔎", name: "magnifying glass tilted right", keywords: "search" },
    Emoji { glyph: "🛠️", name: "hammer and wrench", keywords: "tools" },
    Emoji { glyph: "✔️", name: "check mark", keywords: "done yes check" },
    Emoji { glyph: "✅", name: "check mark button", keywords: "done yes" },
    Emoji { glyph: "❌", name: "cross mark", keywords: "no wrong" },
    Emoji { glyph: "❎", name: "cross mark button", keywords: "no" },
    Emoji { glyph: "⭕", name: "hollow red circle", keywords: "circle" },
    Emoji { glyph: "⛔", name: "no entry", keywords: "stop" },
    Emoji { glyph: "🚫", name: "prohibited", keywords: "no ban" },
    Emoji { glyph: "⚠️", name: "warning", keywords: "warn" },
    Emoji { glyph: "❓", name: "question mark", keywords: "question" },
    Emoji { glyph: "❔", name: "white question mark", keywords: "question" },
    Emoji { glyph: "‼️", name: "double exclamation mark", keywords: "exclamation" },
    Emoji { glyph: "❗", name: "exclamation mark", keywords: "exclamation" },
    Emoji { glyph: "ℹ️", name: "information", keywords: "info" },
    Emoji { glyph: "➕", name: "plus", keywords: "add" },
    Emoji { glyph: "➖", name: "minus", keywords: "subtract" },
    Emoji { glyph: "➗", name: "divide", keywords: "division" },
    Emoji { glyph: "✖️", name: "multiply", keywords: "times" },
    Emoji { glyph: "♻️", name: "recycle", keywords: "recycle" },
    Emoji { glyph: "🔄", name: "counterclockwise arrows", keywords: "refresh" },
    Emoji { glyph: "🔁", name: "repeat", keywords: "loop" },
    Emoji { glyph: "▶️", name: "play button", keywords: "play" },
    Emoji { glyph: "⏸️", name: "pause button", keywords: "pause" },
    Emoji { glyph: "⏹️", name: "stop button", keywords: "stop" },
    Emoji { glyph: "⏭️", name: "next track button", keywords: "next" },
    Emoji { glyph: "⏮️", name: "previous track button", keywords: "previous" },
    Emoji { glyph: "⏩", name: "fast forward", keywords: "forward" },
    Emoji { glyph: "⏪", name: "rewind", keywords: "back" },
    Emoji { glyph: "🔀", name: "shuffle", keywords: "random" },
    Emoji { glyph: "🔃", name: "clockwise arrows", keywords: "refresh" },
    Emoji { glyph: "←", name: "leftwards arrow", keywords: "arrow left" },
    Emoji { glyph: "→", name: "rightwards arrow", keywords: "arrow right" },
    Emoji { glyph: "↑", name: "upwards arrow", keywords: "arrow up" },
    Emoji { glyph: "↓", name: "downwards arrow", keywords: "arrow down" },
    Emoji { glyph: "↔", name: "left right arrow", keywords: "arrow horizontal" },
    Emoji { glyph: "↕", name: "up down arrow", keywords: "arrow vertical" },
    Emoji { glyph: "↖", name: "up left arrow", keywords: "arrow diagonal" },
    Emoji { glyph: "↗", name: "up right arrow", keywords: "arrow diagonal" },
    Emoji { glyph: "↘", name: "down right arrow", keywords: "arrow diagonal" },
    Emoji { glyph: "↙", name: "down left arrow", keywords: "arrow diagonal" },
    Emoji { glyph: "↩", name: "leftwards arrow with hook", keywords: "arrow return" },
    Emoji { glyph: "↪", name: "rightwards arrow with hook", keywords: "arrow return" },
    Emoji { glyph: "⇄", name: "left right arrows", keywords: "arrow swap" },
    Emoji { glyph: "⇅", name: "up down arrows", keywords: "arrow swap" },
    Emoji { glyph: "➡️", name: "right arrow", keywords: "arrow right" },
    Emoji { glyph: "⬅️", name: "left arrow", keywords: "arrow left" },
    Emoji { glyph: "⬆️", name: "up arrow", keywords: "arrow up" },
    Emoji { glyph: "⬇️", name: "down arrow", keywords: "arrow down" },
    Emoji { glyph: "●", name: "black circle", keywords: "circle dot" },
    Emoji { glyph: "○", name: "white circle", keywords: "circle" },
    Emoji { glyph: "■", name: "black square", keywords: "square" },
    Emoji { glyph: "□", name: "white square", keywords: "square" },
    Emoji { glyph: "▲", name: "upwards triangle", keywords: "triangle up" },
    Emoji { glyph: "▼", name: "downwards triangle", keywords: "triangle down" },
    Emoji { glyph: "★", name: "black star", keywords: "star filled" },
    Emoji { glyph: "☆", name: "white star", keywords: "star outline" },
    Emoji { glyph: "✓", name: "check mark symbol", keywords: "check done" },
    Emoji { glyph: "©", name: "copyright", keywords: "copyright" },
    Emoji { glyph: "®", name: "registered", keywords: "registered" },
    Emoji { glyph: "™", name: "trademark", keywords: "trademark" },
];

/// The best matches for a query, exact words first, then prefixes, then
/// substrings. A keyword match ranks like a name prefix.
pub fn search(query: &str, limit: usize) -> Vec<&'static Emoji> {
    let query = query.trim().to_lowercase();
    // Repeated or pasted tokens must not multiply the scan: dedupe and cap
    // how many distinct words a single search scores.
    let mut tokens: Vec<&str> = query.split_whitespace().collect();
    tokens.sort_unstable();
    tokens.dedup();
    tokens.truncate(16);
    if tokens.is_empty() {
        return Vec::new();
    }

    let mut hits: Vec<(u32, usize, &Emoji)> = EMOJIS
        .iter()
        .enumerate()
        .filter_map(|(index, emoji)| {
            let mut score = 0;
            for token in &tokens {
                let best = [emoji.name, emoji.keywords]
                    .into_iter()
                    .flat_map(str::split_whitespace)
                    .filter_map(|word| word_score(word, token))
                    .min()?;
                score += best;
            }
            Some((score, index, emoji))
        })
        .collect();

    hits.sort_by_key(|(score, index, emoji)| (*score, emoji.name.len(), *index));
    hits.into_iter()
        .take(limit)
        .map(|(_, _, emoji)| emoji)
        .collect()
}

/// Scores a single query token against a word: exact, prefix or substring.
fn word_score(word: &str, token: &str) -> Option<u32> {
    if word == token {
        Some(0)
    } else if word.starts_with(token) {
        Some(1)
    } else if word.contains(token) {
        Some(2)
    } else {
        None
    }
}

/// The emoji whose full English name equals the query.
pub fn exact(query: &str) -> Option<&'static Emoji> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return None;
    }
    EMOJIS.iter().find(|emoji| emoji.name == query)
}

#[cfg(test)]
mod tests {
    use super::{exact, search, EMOJIS};

    #[test]
    fn heart_shows_the_red_heart_first() {
        let hits = search("heart", 3);

        assert_eq!(hits[0].glyph, "❤️");
    }

    #[test]
    fn multi_word_queries_narrow_the_match() {
        let hits = search("heart eyes", 3);

        assert_eq!(hits[0].glyph, "😍");
    }

    #[test]
    fn symbols_are_searchable_by_name() {
        let hits = search("arrow", 16);

        assert!(hits.iter().any(|hit| hit.glyph == "→"), "an arrow shows up");
        assert!(
            hits[0].name.ends_with("arrow"),
            "name matches beat keyword matches"
        );
    }

    #[test]
    fn keywords_and_prefixes_match() {
        assert_eq!(search("thumb", 3)[0].glyph, "👍");
        assert_eq!(search("smile", 3)[0].glyph, "😀");
        assert!(!search("check", 5).is_empty());
    }

    #[test]
    fn repeated_tokens_do_not_change_the_results() {
        let query = "heart ".repeat(5_000);
        let repeated: Vec<&str> = search(&query, 5).iter().map(|emoji| emoji.name).collect();
        let single: Vec<&str> = search("heart", 5).iter().map(|emoji| emoji.name).collect();
        assert_eq!(repeated, single);
    }

    #[test]
    fn the_search_is_capped_and_empty_for_unknown_words() {
        assert_eq!(search("star", 1).len(), 1);
        assert!(search("notanemoji", 5).is_empty());
        assert!(search("   ", 5).is_empty());
    }

    #[test]
    fn only_full_names_match_a_global_query() {
        assert_eq!(exact("red heart").map(|emoji| emoji.glyph), Some("❤️"));
        assert_eq!(exact("skull").map(|emoji| emoji.glyph), Some("💀"));
        assert_eq!(exact("heart"), None);
        assert_eq!(exact(""), None);
    }

    #[test]
    fn the_table_is_compact_and_uses_no_duplicate_names() {
        let mut names: Vec<&str> = EMOJIS.iter().map(|emoji| emoji.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), EMOJIS.len());
        assert!(EMOJIS.len() >= 100);
    }

    #[test]
    fn non_bmp_glyphs_encode_as_surrogate_pairs() {
        let grinning = search("grinning", 1)[0];

        assert_eq!(grinning.glyph.encode_utf16().count(), 2);
    }
}
