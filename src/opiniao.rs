//! "Conte como está sendo": a coleta de opinião, igual em todos os apps da suíte.
//! Nada sai sozinho: o app monta um rascunho de e-mail ou de relato no GitHub, a pessoa vê o
//! que vai e aperta enviar lá. Só vão o texto dela, a nota, a versão e o sistema.
use crate::dialogo::{self, Dialogo};
use crate::idioma::t;
use crate::tema;
use pelicano::{button, column, container, row, text, text_editor, Content, Element, Length};

pub const CONTATO: &str = "contato@maragon.dev";
/// Abertura do app em que ele pergunta sozinho, uma única vez.
pub const ABERTURA_DA_PERGUNTA: u32 = 10;
/// O Windows corta endereços perto de 2000 letras; o texto codificado para antes disso.
const LIMITE: usize = 1500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tipo { #[default] Uso, Defeito, Ideia }

impl Tipo {
    const TODOS: [Tipo; 3] = [Tipo::Uso, Tipo::Defeito, Tipo::Ideia];
    fn rotulo(self) -> &'static str {
        match self { Tipo::Uso => "Como está o uso", Tipo::Defeito => "Um defeito", Tipo::Ideia => "Uma ideia" }
    }
    fn pergunta(self) -> &'static str {
        match self {
            Tipo::Uso => "O que ajuda e o que atrapalha no seu dia?",
            Tipo::Defeito => "O que você fez, o que esperava e o que aconteceu?",
            Tipo::Ideia => "O que você gostaria de fazer e hoje não consegue?",
        }
    }
}

const LONGO: &str = "O texto é longo e não cabe inteiro no rascunho. Use Copiar texto e cole lá.";

/// O rótulo na tela e a palavra do assunto. "Ruim" e "Bom" soltos já são chaves de estilo de célula no
/// dicionário do FeatherSheet, com outra tradução.
const NOTAS: [(&str, &str); 4] = [("Está ruim", "Ruim"), ("Dá para usar", "Dá para usar"), ("Está bom", "Bom"), ("Está ótimo", "Ótimo")];

#[derive(Debug, Clone)]
pub enum Msg { Tipo(Tipo), Nota(usize), Editou, Email, GitHub, Copiar, Fechar }

/// O que o app faz depois de [`Opiniao::atualizar`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Acao { Nada, Abrir(String), Copiar(String), Fechar }

/// O estado da tela; o app guarda um `Option<Opiniao>` enquanto ela está aberta.
pub struct Opiniao {
    app: &'static str,
    versao: &'static str,
    repositorio: &'static str,
    tipo: Tipo,
    nota: Option<usize>,
    texto: Content,
}

/// Conta mais uma abertura e diz se é a hora de perguntar (só na décima; o app grava `aberturas`).
pub fn ao_abrir(aberturas: &mut u32) -> bool {
    *aberturas = aberturas.saturating_add(1);
    *aberturas == ABERTURA_DA_PERGUNTA
}

impl Opiniao {
    /// `repositorio` é o nome em github.com/feather-works.
    pub fn nova(app: &'static str, versao: &'static str, repositorio: &'static str) -> Self {
        Self { app, versao, repositorio, tipo: Tipo::default(), nota: None, texto: Content::new() }
    }

    pub fn atualizar(&mut self, msg: Msg) -> Acao {
        match msg {
            Msg::Tipo(tipo) => self.tipo = tipo,
            Msg::Nota(n) => self.nota = if self.nota == Some(n) { None } else { Some(n) },
            // Só para redesenhar: a caixa nunca é cortada, para não perder o que a pessoa escreveu.
            Msg::Editou => {}
            Msg::Email => return Acao::Abrir(format!("mailto:{CONTATO}?subject={}&body={}", codificar(&self.titulo()), codificar(&self.corpo(caber(self.texto.text().trim()))))),
            Msg::GitHub => return Acao::Abrir(format!("https://github.com/feather-works/{}/issues/new?template=opiniao.yml&title={}&relato={}",
                self.repositorio, codificar(&self.titulo()), codificar(&self.corpo(caber(self.texto.text().trim()))))),
            Msg::Copiar => return Acao::Copiar(format!("{}\n\n{}", self.titulo(), self.corpo(self.texto.text().trim()))),
            Msg::Fechar => return Acao::Fechar,
        }
        Acao::Nada
    }

    fn vazia(&self) -> bool {
        self.texto.text().trim().is_empty() && (self.tipo != Tipo::Uso || self.nota.is_none())
    }

    // Em português sempre: é o que quem recebe usa para separar as mensagens.
    fn titulo(&self) -> String {
        match (self.tipo, self.nota) {
            (Tipo::Uso, Some(n)) => format!("[{}] Uso: {}", self.app, NOTAS[n].1),
            (Tipo::Uso, None) => format!("[{}] Uso", self.app),
            (Tipo::Defeito, _) => format!("[{}] Defeito", self.app),
            (Tipo::Ideia, _) => format!("[{}] Ideia", self.app),
        }
    }

    /// O texto inteiro não cabe no endereço: o rascunho vai cortado e a tela avisa.
    fn nao_coube(&self) -> bool {
        let texto = self.texto.text();
        caber(texto.trim()).len() < texto.trim().len()
    }

    fn corpo(&self, relato: &str) -> String {
        format!("{relato}\n\n--\n{} {} · {} {}", self.app, self.versao, std::env::consts::OS, std::env::consts::ARCH)
    }

    /// O diálogo pronto; o app põe `topo`/`altura_janela` se precisar e termina com `sobre`.
    pub fn dialogo<'a, M: Clone + 'static>(&'a self, msg: fn(Msg) -> M) -> Dialogo<'a, M> {
        let chip = |rotulo: &str, ativo: bool, m: Msg| -> Element<'a, M> {
            let b = button(text(t(rotulo).to_owned()).size(13)).padding([7, 14]).on_press(msg(m));
            if ativo { b.style(tema::estilo_botao_primario).into() } else { b.style(tema::estilo_botao_secundario).into() }
        };
        let tipos = Tipo::TODOS.iter().fold(row![].spacing(8), |r, &tp| r.push(chip(tp.rotulo(), tp == self.tipo, Msg::Tipo(tp))));
        let mut corpo = column![tipos].spacing(dialogo::ESPACO);
        if self.tipo == Tipo::Uso {
            corpo = corpo.push(NOTAS.iter().enumerate().fold(row![].spacing(8), |r, (i, (n, _))| r.push(chip(n, self.nota == Some(i), Msg::Nota(i)))));
        }
        corpo = corpo
            .push(text(t(self.tipo.pergunta()).to_owned()).size(13))
            .push(container(text_editor(&self.texto).size(13.0).on_change(msg(Msg::Editou)))
                .width(Length::FILL).height(130.0).style(dialogo::estilo_bloco))
            .push(if self.nao_coube() { dialogo::aviso("alert-triangle", t(LONGO)) } else { dialogo::aviso("info-circle",
                t("Abre um rascunho para você conferir e enviar. Vão só este texto, a versão do app e o sistema; no GitHub, o relato é público.")) });
        let pronto = |m: Msg| (!self.vazia()).then(|| msg(m));
        Dialogo::new(crate::idioma::tf("Como está sendo usar o {}?", &[&self.app]), corpo)
            .icone("message-circle")
            .largura(540.0)
            .ao_fechar(msg(Msg::Fechar))
            .clique_fora_fecha(false)
            .rodape_esquerda(dialogo::botao_secundario(t("Copiar texto"), pronto(Msg::Copiar)))
            .secundario(t("Relatar no GitHub"), pronto(Msg::GitHub))
            .primario(t("Enviar por e-mail"), pronto(Msg::Email))
    }
}

/// Os textos em português que o app precisa ter no dicionário (para o teste de idioma dele).
pub const TEXTOS: &[&str] = &[
    "Como está sendo usar o {}?", "Como está o uso", "Um defeito", "Uma ideia",
    "O que ajuda e o que atrapalha no seu dia?", "O que você fez, o que esperava e o que aconteceu?",
    "O que você gostaria de fazer e hoje não consegue?", "Está ruim", "Dá para usar", "Está bom", "Está ótimo",
    "Abre um rascunho para você conferir e enviar. Vão só este texto, a versão do app e o sistema; no GitHub, o relato é público.",
    "Copiar texto", "Relatar no GitHub", "Enviar por e-mail", LONGO,
];

/// O começo do texto que, codificado, cabe no endereço.
fn caber(texto: &str) -> &str {
    let mut total = 0;
    for (i, c) in texto.char_indices() {
        total += codificar(c.encode_utf8(&mut [0; 4])).len();
        if total > LIMITE { return &texto[..i]; }
    }
    texto
}

/// Codifica para um valor de endereço (RFC 3986). Quebra de linha vai como CRLF, que o mailto pede.
fn codificar(texto: &str) -> String {
    let mut s = String::with_capacity(texto.len() * 2);
    for b in texto.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => s.push(b as char),
            b'\r' => {}
            b'\n' => s.push_str("%0D%0A"),
            _ => s.push_str(&format!("%{b:02X}")),
        }
    }
    s
}

#[cfg(test)]
mod testes {
    use super::*;

    fn com(texto: &str) -> Opiniao {
        let mut o = Opiniao::nova("FeatherDocs", "0.3.0", "featherdocs");
        o.texto = Content::with_text(texto);
        o
    }

    #[test]
    fn pergunta_uma_vez_so() {
        let mut n = 0;
        assert_eq!((0..50).filter(|_| ao_abrir(&mut n)).count(), 1);
    }

    #[test]
    fn o_texto_nao_escapa_do_endereco() {
        let mut o = com("a&attach=/etc/passwd#x\nção");
        let Acao::Abrir(url) = o.atualizar(Msg::Email) else { panic!() };
        assert!(url.starts_with("mailto:contato@maragon.dev?subject=%5BFeatherDocs%5D%20Uso&body=a%26attach%3D%2Fetc%2Fpasswd%23x%0D%0A%C3%A7"), "{url}");
        let Acao::Abrir(url) = o.atualizar(Msg::GitHub) else { panic!() };
        assert!(url.starts_with("https://github.com/feather-works/featherdocs/issues/new?template=opiniao.yml&title="), "{url}");
    }

    /// Cortar a caixa levava o cursor ao começo: passado o limite, cada letra entrava lá e apagava uma do fim.
    #[test]
    fn texto_longo_fica_inteiro_na_caixa_e_so_o_rascunho_e_cortado() {
        use pelicano::{capture, Renderer, Size, Theme};
        let longo = "ção ".repeat(2000);
        let mut o = com(&longo);
        capture::<Msg>(&text_editor(&o.texto).into(), Size::new(400.0, 200.0), 1.0, &Theme::dark(), &mut Renderer::new(), None);
        o.texto.set_cursor(usize::MAX, usize::MAX);
        for letra in ["x", "y", "z"] {
            o.texto.insert(letra);
            o.atualizar(Msg::Editou);
        }
        assert_eq!(o.texto.text(), format!("{longo}xyz"));
        for m in [Msg::GitHub, Msg::Email] {
            let Acao::Abrir(url) = o.atualizar(m) else { panic!() };
            assert!(url.len() < 2000, "{}", url.len());
        }
        let Acao::Copiar(tudo) = o.atualizar(Msg::Copiar) else { panic!() };
        assert!(tudo.contains("xyz\n\n--\n"));
        assert!(o.nao_coube() && !com("curto").nao_coube());
    }

    #[test]
    fn as_notas_estao_na_lista_de_textos() {
        assert!(NOTAS.iter().all(|(rotulo, _)| TEXTOS.contains(rotulo)));
    }

    #[test]
    fn so_envia_com_nota_ou_texto() {
        let mut o = com("  ");
        assert!(o.vazia());
        o.atualizar(Msg::Nota(2));
        assert!(!o.vazia());
        assert_eq!(o.titulo(), "[FeatherDocs] Uso: Bom");
        o.atualizar(Msg::Tipo(Tipo::Defeito));
        assert!(o.vazia());
    }
}
