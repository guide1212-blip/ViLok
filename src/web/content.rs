use super::json_string;

pub struct Example {
    pub id: &'static str,
    pub category: &'static str,
    pub title: &'static str,
    pub difficulty: &'static str,
    pub description: &'static str,
    pub expected: &'static str,
    pub default_input: &'static str,
    pub code: &'static str,
}

pub struct Lesson {
    pub id: u32,
    pub title: &'static str,
    pub explanation: &'static str,
    pub exercise: &'static str,
    pub expected: &'static str,
    pub hint: &'static str,
    pub default_input: &'static str,
    pub code: &'static str,
}

pub const EXAMPLES: &[Example] = &[
    Example {
        id: "quiz",
        category: "Interactive programs",
        title: "Simple quiz",
        difficulty: "Beginner",
        description: "Asks an addition question and checks the answer (from examples/quiz.vilok).",
        expected: "With input 15, prints 'Correct!'. With any other whole number, prints 'The answer is 15.'.",
        default_input: "15",
        code: r#"show "What is 8 + 7?"
ask for a number as answer
if answer is 15
    show "Correct!"
otherwise
    show "The answer is 15."
end if"#,
    },
    Example {
        id: "hello",
        category: "Getting started",
        title: "Hello World",
        difficulty: "Beginner",
        description: "Displays a single friendly greeting on screen.",
        expected: "Prints 'Hello, world!'.",
        default_input: "",
        code: r#"show "Hello, world!""#,
    },
    Example {
        id: "greeting",
        category: "Getting started",
        title: "Personalized greeting",
        difficulty: "Beginner",
        description: "Asks for your name and welcomes you on one line.",
        expected: "With input Sam, prints 'Welcome! Sam'.",
        default_input: "Sam",
        code: r#"show "What is your name?"
ask for text as name
show "Welcome!" with name"#,
    },
    Example {
        id: "price",
        category: "Text and numbers",
        title: "Adding two prices",
        difficulty: "Beginner",
        description: "Stores a price and adds 5 to it (from examples/price.vilok).",
        expected: "Prints 25.",
        default_input: "",
        code: r#"set price to 20
set price to price + 5
show price"#,
    },
    Example {
        id: "lists",
        category: "Practical examples",
        title: "Grocery list",
        difficulty: "Beginner+",
        description: "Creates a bounded list, reads its length and items, and safely updates it.",
        expected: "Prints the starting item count, the first item, and the updated grocery list.",
        default_input: "",
        code: r#"set groceries to list of "milk", "bread", "eggs"
show "Items:" with length of groceries
show "First:" with item 1 of groceries
add "apples" to groceries
replace item 2 of groceries with "wholegrain bread"
remove item 3 from groceries
show groceries"#,
    },
    Example {
        id: "records",
        category: "Practical examples",
        title: "Product record (draft syntax)",
        difficulty: "Beginner+",
        description: "Builds a bounded structured value, reads its fields and updates the quantity.",
        expected: "Prints the product name, stock value and updated fields in name order.",
        default_input: "",
        code: r#"set product to record
    name: "Notebook"
    quantity: 12
    unit_price: 2.50
end record
set quantity of product to 15
set inventory_value to (quantity of product) * (unit_price of product)
show name of product
show "Stock value:" with inventory_value
show product"#,
    },
    Example {
        id: "shopping",
        category: "Practical examples",
        title: "Shopping total",
        difficulty: "Beginner+",
        description: "Greets the shopper, asks how many items, adds their prices (from examples/shopping.vilok).",
        expected: "With inputs Sam, 2, 10, 15, prints 'Welcome! Sam' and 'Total in dollars: 25'.",
        default_input: "Sam\n2\n10\n15",
        code: r#"show "What is your name?"
ask for text as name
show "Welcome!" with name
show "How many items are you buying?"
ask for a number as items
set total to 0
repeat items times
    show "Enter the price in whole dollars."
    ask for a number as price
    set total to total + price
end repeat
if items is 0
    show "Your basket is empty."
otherwise
    show "Total in dollars:" with total
end if"#,
    },
    Example {
        id: "savings",
        category: "Practical examples",
        title: "Savings tracker",
        difficulty: "Beginner+",
        description: "Adds three weekly deposits to a starting balance.",
        expected: "With inputs 20, 35, 15, prints 'Total saved: 70'.",
        default_input: "20\n35\n15",
        code: r#"set saved to 0
repeat 3 times
    show "How much did you save this week?"
    ask for a number as deposit
    set saved to saved + deposit
end repeat
show "Total saved:" with saved"#,
    },
    Example {
        id: "counter",
        category: "Repetition",
        title: "Counter",
        difficulty: "Beginner",
        description: "Counts up from 1 to 5 inside a repeat block.",
        expected: "Prints 1, 2, 3, 4, and 5 on separate lines.",
        default_input: "",
        code: r#"set count to 0
repeat 5 times
    set count to count + 1
    show count
end repeat"#,
    },
    Example {
        id: "reading",
        category: "Decisions",
        title: "Reading tracker",
        difficulty: "Beginner+",
        description: "Checks whether your pages read today reach a goal of 20.",
        expected: "With input 20, prints 'Goal reached!'.",
        default_input: "20",
        code: r#"note Check the reading goal.
show "How many pages did you read today?"
ask for a number as pages
if pages is at least 20
    show "Goal reached!"
otherwise
    show "Keep reading when you can."
end if"#,
    },
    Example {
        id: "packing",
        category: "Challenges",
        title: "Packing checklist",
        difficulty: "Challenge",
        description: "Asks if you packed a charger and reminds you if you answer no.",
        expected: "With input yes, prints 'Ready to go!'. With no, prints 'Remember your charger.'.",
        default_input: "yes",
        code: r#"show "Did you pack your charger? (yes or no)"
ask for text as packed
if packed is "yes"
    show "Ready to go!"
otherwise
    show "Remember your charger."
end if"#,
    },
    Example {
        id: "unicode",
        category: "Text and numbers",
        title: "World greetings (Unicode)",
        difficulty: "Beginner",
        description: "Shows UTF-8 text in Bengali, Arabic, Japanese, accented European letters, and emoji.",
        expected: "Prints all five multilingual greeting lines cleanly.",
        default_input: "",
        code: r#"show "হ্যালো! (Bengali)"
show "مرحبا! (Arabic)"
show "こんにちは! (Japanese)"
show "Café, naïve, résumé (European)"
show "Ready to learn ViLok! 🚀""#,
    },
    Example {
        id: "discount",
        category: "Practical examples",
        title: "Order discount",
        difficulty: "Beginner+",
        description: "Uses a note, multiplication, subtraction and and-comparisons (from examples/discount.vilok).",
        expected: "With inputs 120 and 2, prints 'Subtotal: 240', 'Discount: 10', and 'Total: 230'.",
        default_input: "120\n2",
        code: r#"note Work out a small order discount.
show "What is the price?"
ask for a number as price
show "How many items?"
ask for a number as quantity
set subtotal to price * quantity
show "Subtotal:" with subtotal
if subtotal is at least 100 and quantity is more than 1
    set discount to 10
otherwise
    set discount to 0
end if
if discount is more than 0
    show "Discount:" with discount
    set total to subtotal - discount
    show "Total:" with total
otherwise
    show "No discount."
end if"#,
    },
];

pub const LESSONS: &[Lesson] = &[
    Lesson {
        id: 1,
        title: "Your first ViLok program",
        explanation: "Every ViLok line starts with a plain English command. Click Run to see it work.",
        exercise: "Change the message inside the quotes to your own greeting, then run it.",
        expected: "Your custom message appears in the Output panel.",
        hint: "Keep straight double quotes around the text.",
        default_input: "",
        code: r#"show "Hello, ViLok!""#,
    },
    Lesson {
        id: 2,
        title: "Displaying text",
        explanation: "Each `show` command prints one line. A line starting with `note` is a note and is skipped. Blank lines help keep programs easy to read.",
        exercise: "Add a third `show` line with your favorite hobby.",
        expected: "Three lines appear in the Output panel.",
        hint: "Example: show \"Drawing\"",
        default_input: "",
        code: r#"note Two lines to start.
show "Line one"
show "Line two""#,
    },
    Lesson {
        id: 3,
        title: "Storing information",
        explanation: "`set` gives a name to a piece of text or a number so you can use it again later.",
        exercise: "Change the color to \"green\" and run again.",
        expected: "Prints green.",
        hint: "Only change the word inside the quotes.",
        default_input: "",
        code: r#"set color to "blue"
show color"#,
    },
    Lesson {
        id: 4,
        title: "Working with numbers",
        explanation: "You can add, subtract and multiply whole numbers using `+`, `-` and `*` with spaces around the sign.",
        exercise: "Change `5` to `10` so the final number becomes `30`.",
        expected: "Prints 30.",
        hint: "Edit line 2: set price to price + 10",
        default_input: "",
        code: r#"set price to 20
set price to price + 5
show price"#,
    },
    Lesson {
        id: 5,
        title: "Asking questions",
        explanation: "`ask for text as name` saves the user's reply. In this playground, put replies in Input lines. `with` joins text and values with one space.",
        exercise: "Change the Input line from Sam to your own name and run.",
        expected: "Prints 'Hello! Sam' for input Sam.",
        hint: "Look under the Output panel for Input lines.",
        default_input: "Sam",
        code: r#"show "What is your name?"
ask for text as name
show "Hello!" with name"#,
    },
    Lesson {
        id: 6,
        title: "Making decisions",
        explanation: "`if` compares two values using words like `is` or `is at least`. Always close it with `end if`.",
        exercise: "Change the Input line to 10 and run to see the `otherwise` path.",
        expected: "Prints 'The answer is 15.' for 10, and 'Correct!' for 15.",
        hint: "Try typing 10 in Input lines.",
        default_input: "15",
        code: r#"show "What is 8 + 7?"
ask for a number as answer
if answer is 15
    show "Correct!"
otherwise
    show "The answer is 15."
end if"#,
    },
    Lesson {
        id: 7,
        title: "Repeating instructions",
        explanation: "`repeat N times` runs the lines inside until `end repeat`.",
        exercise: "Change `3` to `5` so the counter finishes at 5.",
        expected: "Prints 1 through 5.",
        hint: "Edit line 2: repeat 5 times",
        default_input: "",
        code: r#"set count to 0
repeat 3 times
    set count to count + 1
    show count
end repeat"#,
    },
    Lesson {
        id: 8,
        title: "Building a small interactive program",
        explanation: "Combine `ask`, `repeat`, `set`, `with` and `if` to total items in a basket.",
        exercise: "Change Input lines to buy 3 items priced 5, 10, and 15.",
        expected: "Prints 'Total in dollars: 25' for the default inputs.",
        hint: "Input lines:\nSam\n3\n5\n10\n15",
        default_input: "Sam\n2\n10\n15",
        code: r#"show "What is your name?"
ask for text as name
show "Welcome!" with name
show "How many items?"
ask for a number as items
set total to 0
repeat items times
    show "Price in dollars?"
    ask for a number as price
    set total to total + price
end repeat
if items is 0
    show "Empty basket."
otherwise
    show "Total in dollars:" with total
end if"#,
    },
    Lesson {
        id: 9,
        title: "Understanding errors",
        explanation: "ViLok checks every line before running. Click Check on this program to inspect the error.",
        exercise: "Fix the missing `end if` so Check passes and Run prints 'Ready!'.",
        expected: "Check passed. No steps ran.",
        hint: "Add a line saying: end if",
        default_input: "",
        code: r#"set ready to 1
if ready is 1
    show "Ready!""#,
    },
    Lesson {
        id: 10,
        title: "Writing your own program",
        explanation: "You know all the commands in ViLok 0.3! Modify this starter into your own mini app.",
        exercise: "Change the question, expected answer, and messages, then download it as a .vilok file.",
        expected: "Your custom program passes Check and runs cleanly.",
        hint: "Use the Download button above the editor when finished.",
        default_input: "12",
        code: r#"show "What is 6 + 6?"
ask for a number as answer
if answer is 12
    show "Nice work!"
otherwise
    show "Try again: 6 + 6 is 12."
end if"#,
    },
];

pub const AI_INTRO: &str = "Copy this into ChatGPT, Claude, Gemini, or Copilot so it writes valid ViLok 0.3 code. Never share passwords, API keys, or private files.";

pub const AI_TIPS: &[&str] = &[
    "Curly quotes around text instead of straight double quotes.",
    "Using else, ==, >, or # comments which ViLok does not support.",
    "Mixing text and numbers inside + instead of using with.",
    "Mixing + and * without brackets, or mixing and/or in one if.",
    "Forgetting end if or end repeat. Always click Check first.",
];

pub const AI_PROMPT_TEMPLATE: &str = r#"Write a ViLok 0.3 program using ONLY these approved forms:
- show "text", show name, show whole_number, show a + b, show "Total:" with total
- set name to value (text in straight double quotes, whole number -9223372036854775808..9223372036854775807, a + b, or text joined with with)
- ask for text as name
- ask for a number as age
- if a is b / if a is not b / if a is more than b / if a is less than b / if a is at least b / if a is at most b ... otherwise ... end if
- if a is at least 13 and a is at most 19 (use and or or, never both in one if)
- repeat 3 times ... end repeat
- note any words on their own line

Rules:
- Lowercase commands only, one command per line.
- Straight double quotes only (no curly quotes).
- Variable names use lowercase letters with _ between words, like item_price. Avoid reserved words such as set, to, is, show, ask, with, note.
- Use +, -, * with spaces around the sign. Chain the same sign left to right, or add brackets to mix signs: total + (price * 2).
- Use with to join text and numbers; it adds one space. Never use + for text.
- Ordering comparisons (more, less, at least, at most) work on numbers only.
- Set every name before using it on every path.
- No decimals, division (/), lists, functions, or file access. If a task needs them, say so in one sentence.

Task: [Describe your program here]"#;

/// True when a line is a ViLok `note` line: optional leading spaces, then
/// `note` alone or `note` followed by whitespace.
pub fn is_note_line(line: &str) -> bool {
    let rest = line.trim_start_matches(|ch: char| ch.is_whitespace());
    rest == "note"
        || rest
            .strip_prefix("note")
            .is_some_and(|after| after.starts_with(|ch: char| ch.is_whitespace()))
}

/// True when pressing Enter after this line should add one indentation step.
pub fn should_indent_after(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed == "otherwise" {
        return true;
    }
    if let Some(rest) = trimmed.strip_prefix("if")
        && rest.starts_with(|ch: char| ch.is_whitespace())
    {
        return !rest.trim().is_empty();
    }
    if let Some(rest) = trimmed.strip_prefix("repeat")
        && rest.starts_with(|ch: char| ch.is_whitespace())
    {
        let after = rest.trim_start();
        if let Some(before) = after.strip_suffix("times") {
            return before.chars().last().is_some_and(|ch| ch.is_whitespace())
                && !before.trim().is_empty();
        }
    }
    false
}

/// JSON payload used by the browser playground UI. All lesson/example text
/// stays in Rust so the JavaScript side only renders and runs it.
pub fn playground_json() -> String {
    let mut out = String::new();
    out.push_str("{\"examples\":[");
    for (index, example) in EXAMPLES.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"id\":");
        out.push_str(&json_string(example.id));
        out.push_str(",\"category\":");
        out.push_str(&json_string(example.category));
        out.push_str(",\"title\":");
        out.push_str(&json_string(example.title));
        out.push_str(",\"difficulty\":");
        out.push_str(&json_string(example.difficulty));
        out.push_str(",\"description\":");
        out.push_str(&json_string(example.description));
        out.push_str(",\"expected\":");
        out.push_str(&json_string(example.expected));
        out.push_str(",\"defaultInput\":");
        out.push_str(&json_string(example.default_input));
        out.push_str(",\"code\":");
        out.push_str(&json_string(example.code));
        out.push('}');
    }
    out.push_str("],\"lessons\":[");
    for (index, lesson) in LESSONS.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"id\":");
        out.push_str(&lesson.id.to_string());
        out.push_str(",\"title\":");
        out.push_str(&json_string(lesson.title));
        out.push_str(",\"explanation\":");
        out.push_str(&json_string(lesson.explanation));
        out.push_str(",\"exercise\":");
        out.push_str(&json_string(lesson.exercise));
        out.push_str(",\"expected\":");
        out.push_str(&json_string(lesson.expected));
        out.push_str(",\"hint\":");
        out.push_str(&json_string(lesson.hint));
        out.push_str(",\"defaultInput\":");
        out.push_str(&json_string(lesson.default_input));
        out.push_str(",\"code\":");
        out.push_str(&json_string(lesson.code));
        out.push('}');
    }
    out.push_str("],\"aiIntro\":");
    out.push_str(&json_string(AI_INTRO));
    out.push_str(",\"aiPrompt\":");
    out.push_str(&json_string(AI_PROMPT_TEMPLATE));
    out.push_str(",\"aiTips\":[");
    for (index, tip) in AI_TIPS.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&json_string(tip));
    }
    out.push_str("]}");
    out
}
