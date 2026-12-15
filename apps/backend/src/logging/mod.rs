use std::io::{self, Write};

use tracing::Level;
use tracing_subscriber::{
  EnvFilter, fmt::writer::MakeWriter, layer::SubscriberExt,
  util::SubscriberInitExt,
};

enum Output {
  Stdout(io::Stdout),
  Stderr(io::Stderr),
}

impl Write for Output {
  fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
    match self {
      Self::Stdout(writer) => writer.write(buffer),
      Self::Stderr(writer) => writer.write(buffer),
    }
  }

  fn flush(&mut self) -> io::Result<()> {
    match self {
      Self::Stdout(writer) => writer.flush(),
      Self::Stderr(writer) => writer.flush(),
    }
  }
}

#[derive(Clone, Copy)]
struct SplitWriter;

impl<'a> MakeWriter<'a> for SplitWriter {
  type Writer = Output;

  fn make_writer(&'a self) -> Self::Writer {
    Output::Stdout(io::stdout())
  }

  fn make_writer_for(
    &'a self,
    metadata: &tracing::Metadata<'_>,
  ) -> Self::Writer {
    if *metadata.level() == Level::WARN || *metadata.level() == Level::ERROR {
      Output::Stderr(io::stderr())
    } else {
      Output::Stdout(io::stdout())
    }
  }
}

pub fn init(level: &str) -> Result<(), String> {
  let filter = EnvFilter::try_new(level).map_err(|error| error.to_string())?;
  let formatting = tracing_subscriber::fmt::layer()
    .with_writer(SplitWriter)
    .with_target(true)
    .with_thread_ids(false)
    .with_file(false)
    .with_line_number(false);

  tracing_subscriber::registry()
    .with(filter)
    .with(formatting)
    .try_init()
    .map_err(|error| error.to_string())
}
