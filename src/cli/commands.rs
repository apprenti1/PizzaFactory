use crate::cli::{ClientAction, ClientArgs, StartArgs};
use crate::core;

pub async fn run_start(args: StartArgs) {
    if let Err(e) = core::start_node(args).await {
        eprintln!("node error: {e}");
    }
}

pub async fn run_client(args: ClientArgs) {
    let result = match args.action {
        ClientAction::ListRecipes => {
            core::send_list_recipes(args.peer).await
        }
        ClientAction::GetRecipe { name } => {
            core::send_get_recipe(args.peer, name).await
        }
        ClientAction::Order { recipe } => {
            core::send_order(args.peer, recipe).await
        }
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

pub fn run_list_capabilities() {
    core::list_capabilities();
}
