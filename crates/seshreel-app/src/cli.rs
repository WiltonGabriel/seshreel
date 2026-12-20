use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(name = "seshreel", version, about = "Gravador automático não-invasivo via OBS com IA e memória de episódios")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,

    /// Executa o daemon sem bandeja do sistema
    #[arg(long, global = true)]
    pub headless: bool,

    /// Porta HTTP local (sobrescreve o valor salvo em Ajustes)
    #[arg(long, global = true)]
    pub port: Option<u16>,

    /// Abre a interface web no navegador ao iniciar
    #[arg(long, global = true)]
    pub open: bool,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Inicia o daemon principal e a Web UI local
    Daemon,
    /// Executa um jogo/app avisando o daemon (nunca bloqueia o jogo)
    Run {
        #[arg(long)]
        game: String,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, required = true)]
        command: Vec<String>,
    },
    /// Consulta o status rápido do daemon local
    Status,
}
