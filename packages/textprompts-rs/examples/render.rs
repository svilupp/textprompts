use textprompts::{Error, Inputs, Prompt};

fn main() -> Result<(), Error> {
    let prompt: Prompt = "Hello {name}{if excited}!{else}.{end}".parse()?;
    let inputs = Inputs::new().var("name", "Ada").flag("excited", true);
    println!("{}", prompt.format(&inputs)?);
    Ok(())
}
