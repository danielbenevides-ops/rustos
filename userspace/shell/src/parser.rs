//! Command line parser for shell

use std::path::PathBuf;
use anyhow::{Result, anyhow};

#[derive(Debug, Clone)]
pub struct ParsedCommand {
    pub command: String,
    pub args: Vec<String>,
    pub redirects: Vec<Redirect>,
    pub background: bool,
    pub pipe_to: Option<Box<ParsedCommand>>,
    pub and_next: Option<Box<ParsedCommand>>,
    pub or_next: Option<Box<ParsedCommand>>,
}

#[derive(Debug, Clone)]
pub struct Redirect {
    pub fd: i32,
    pub path: PathBuf,
    pub append: bool,
    pub heredoc: bool,
    pub heredoc_delimiter: Option<String>,
}

pub fn parse_command(input: &str) -> Result<(String, Vec<String>, Vec<Redirect>, bool)> {
    let mut parser = Parser::new(input);
    let cmd = parser.parse_command()?;
    
    let background = cmd.background;
    let redirects = cmd.redirects;
    let pipe_to = cmd.pipe_to;
    let and_next = cmd.and_next;
    let or_next = cmd.or_next;
    
    // For now, just return the main command
    // Pipelines and lists would be handled at a higher level
    Ok((cmd.command, cmd.args, redirects, background))
}

struct Parser {
    input: String,
    pos: usize,
    len: usize,
}

impl Parser {
    fn new(input: &str) -> Self {
        Self {
            input: input.to_string(),
            pos: 0,
            len: input.len(),
        }
    }
    
    fn parse_command(&mut self) -> Result<ParsedCommand> {
        self.skip_whitespace();
        
        if self.is_at_end() {
            return Err(anyhow!("empty command"));
        }
        
        let mut command = String::new();
        let mut args = Vec::new();
        let mut redirects = Vec::new();
        let mut background = false;
        
        // Parse command name
        command = self.parse_word()?;
        
        // Parse arguments and redirects
        while !self.is_at_end() {
            self.skip_whitespace();
            
            if self.is_at_end() {
                break;
            }
            
            let ch = self.peek();
            
            match ch {
                '|' => {
                    if self.peek_next() == Some('|') {
                        // || operator
                        self.advance();
                        self.advance();
                        self.skip_whitespace();
                        let next = self.parse_command()?;
                        return Ok(ParsedCommand {
                            command,
                            args,
                            redirects,
                            background,
                            pipe_to: None,
                            and_next: None,
                            or_next: Some(Box::new(next)),
                        });
                    } else {
                        // | pipe
                        self.advance();
                        self.skip_whitespace();
                        let next = self.parse_command()?;
                        return Ok(ParsedCommand {
                            command,
                            args,
                            redirects,
                            background,
                            pipe_to: Some(Box::new(next)),
                            and_next: None,
                            or_next: None,
                        });
                    }
                }
                '&' => {
                    if self.peek_next() == Some('&') {
                        // && operator
                        self.advance();
                        self.advance();
                        self.skip_whitespace();
                        let next = self.parse_command()?;
                        return Ok(ParsedCommand {
                            command,
                            args,
                            redirects,
                            background,
                            pipe_to: None,
                            and_next: Some(Box::new(next)),
                            or_next: None,
                        });
                    } else {
                        // & background
                        self.advance();
                        background = true;
                        break;
                    }
                }
                ';' => {
                    self.advance();
                    break;
                }
                '>' | '<' => {
                    let redirect = self.parse_redirect()?;
                    redirects.push(redirect);
                }
                _ => {
                    let arg = self.parse_word()?;
                    args.push(arg);
                }
            }
        }
        
        Ok(ParsedCommand {
            command,
            args,
            redirects,
            background,
            pipe_to: None,
            and_next: None,
            or_next: None,
        })
    }
    
    fn parse_word(&mut self) -> Result<String> {
        let mut word = String::new();
        let mut in_single_quote = false;
        let mut in_double_quote = false;
        let mut escape_next = false;
        
        while !self.is_at_end() {
            let ch = self.peek();
            
            if escape_next {
                word.push(ch);
                self.advance();
                escape_next = false;
                continue;
            }
            
            match ch {
                '\\' => {
                    if in_single_quote {
                        word.push(ch);
                    } else {
                        escape_next = true;
                    }
                    self.advance();
                }
                '\'' => {
                    if !in_double_quote {
                        in_single_quote = !in_single_quote;
                    } else {
                        word.push(ch);
                    }
                    self.advance();
                }
                '"' => {
                    if !in_single_quote {
                        in_double_quote = !in_double_quote;
                    } else {
                        word.push(ch);
                    }
                    self.advance();
                }
                '$' => {
                    if !in_single_quote {
                        word.push(ch);
                        self.advance();
                        // Parse variable name
                        while !self.is_at_end() {
                            let ch = self.peek();
                            if ch.is_alphanumeric() || ch == '_' {
                                word.push(ch);
                                self.advance();
                            } else {
                                break;
                            }
                        }
                    } else {
                        word.push(ch);
                        self.advance();
                    }
                }
                ' ' | '\t' | '\n' | '|' | '&' | ';' | '>' | '<' => {
                    if in_single_quote || in_double_quote {
                        word.push(ch);
                        self.advance();
                    } else {
                        break;
                    }
                }
                _ => {
                    word.push(ch);
                    self.advance();
                }
            }
        }
        
        Ok(word)
    }
    
    fn parse_redirect(&mut self) -> Result<Redirect> {
        let mut fd = None;
        
        // Check for file descriptor prefix (e.g., 2>&1)
        if self.peek().is_ascii_digit() {
            let mut num = String::new();
            while !self.is_at_end() && self.peek().is_ascii_digit() {
                num.push(self.peek());
                self.advance();
            }
            fd = Some(num.parse().unwrap_or(1));
        }
        
        let ch = self.peek();
        let mut append = false;
        let mut heredoc = false;
        
        match ch {
            '>' => {
                self.advance();
                if self.peek() == '>' {
                    self.advance();
                    append = true;
                }
            }
            '<' => {
                self.advance();
                if self.peek() == '<' {
                    self.advance();
                    heredoc = true;
                }
            }
            _ => return Err(anyhow!("expected redirect operator")),
        }
        
        self.skip_whitespace();
        
        if heredoc {
            // Parse heredoc delimiter
            let delimiter = self.parse_word()?;
            return Ok(Redirect {
                fd: fd.unwrap_or(0),
                path: PathBuf::new(),
                append: false,
                heredoc: true,
                heredoc_delimiter: Some(delimiter),
            });
        }
        
        let path = self.parse_word()?;
        
        Ok(Redirect {
            fd: fd.unwrap_or(if ch == '<' { 0 } else { 1 }),
            path: PathBuf::from(path),
            append,
            heredoc: false,
            heredoc_delimiter: None,
        })
    }
    
    fn skip_whitespace(&mut self) {
        while !self.is_at_end() {
            let ch = self.peek();
            if ch == ' ' || ch == '\t' || ch == '\n' {
                self.advance();
            } else {
                break;
            }
        }
    }
    
    fn peek(&self) -> char {
        self.input.chars().nth(self.pos).unwrap_or('\0')
    }
    
    fn peek_next(&self) -> Option<char> {
        self.input.chars().nth(self.pos + 1)
    }
    
    fn advance(&mut self) {
        if !self.is_at_end() {
            self.pos += 1;
        }
    }
    
    fn is_at_end(&self) -> bool {
        self.pos >= self.len
    }
}