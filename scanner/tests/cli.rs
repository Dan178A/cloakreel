//! Pruebas de integración del binario `cloak-scan`.
//!
//! Cubren el contrato observable por CI: códigos de salida, enmascaramiento,
//! fail-closed, recorrido con `.gitignore`, metadatos EXIF, limpieza de EXIF y
//! auditoría de video con `ffprobe`.

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_cloak-scan");

struct Fixture {
    dir: TempDir,
}

impl Fixture {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().expect("no se pudo crear el directorio temporal"),
        }
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn write(&self, relative: &str, bytes: &[u8]) -> PathBuf {
        let path = self.path().join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("no se pudo crear el directorio");
        }
        fs::write(&path, bytes).expect("no se pudo escribir el archivo");
        path
    }

    fn denylist(&self, content: &str) -> PathBuf {
        self.write("denylist.txt", content.as_bytes())
    }
}

fn run(args: &[&str]) -> Output {
    run_with_env(args, &[])
}

fn run_with_env(args: &[&str], environment: &[(&str, &str)]) -> Output {
    let mut command = Command::new(BIN);
    command.args(args);
    for (key, value) in environment {
        command.env(key, value);
    }
    command.output().expect("no se pudo ejecutar cloak-scan")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn scan_args<'a>(denylist: &'a Path, target: &'a Path) -> Vec<String> {
    vec![
        "--denylist".to_string(),
        denylist.display().to_string(),
        "--target".to_string(),
        target.display().to_string(),
    ]
}

fn args_of(values: &[String]) -> Vec<&str> {
    values.iter().map(String::as_str).collect()
}

#[test]
fn fails_closed_when_denylist_is_missing() {
    let fixture = Fixture::new();
    fixture.write("nota.md", b"contenido publico");
    let output = run(&args_of(&scan_args(
        &fixture.path().join("no-existe.txt"),
        fixture.path(),
    )));

    assert_eq!(output.status.code(), Some(2));
    let message = stderr(&output);
    assert!(message.contains("denylist no encontrada"), "{message}");
    assert!(message.contains("fail-closed"), "{message}");
    assert!(!stdout(&output).contains("limpio"));
}

#[test]
fn fails_closed_when_denylist_is_empty_or_only_comments() {
    let fixture = Fixture::new();
    fixture.write("nota.md", b"contenido publico");

    for content in ["", "# solo un comentario\n\n   \n"] {
        let denylist = fixture.denylist(content);
        let output = run(&args_of(&scan_args(&denylist, fixture.path())));
        assert_eq!(output.status.code(), Some(2), "caso: {content:?}");
        assert!(
            stderr(&output).contains("denylist vacía"),
            "{}",
            stderr(&output)
        );
    }
}

#[test]
fn fails_closed_when_target_is_missing() {
    let fixture = Fixture::new();
    let denylist = fixture.denylist("ClienteConfidencial\n");
    let output = run(&args_of(&scan_args(
        &denylist,
        &fixture.path().join("no-existe"),
    )));
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("no existe"), "{}", stderr(&output));
}

#[test]
fn clean_target_exits_zero() {
    let fixture = Fixture::new();
    let denylist = fixture.denylist("ClienteConfidencial\n");
    fixture.write("nota.md", b"contenido totalmente publico\n");

    let output = run(&args_of(&scan_args(&denylist, fixture.path())));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(stdout(&output).contains("limpio"));
}

#[test]
fn finding_exits_one_and_masks_the_term() {
    let fixture = Fixture::new();
    let denylist = fixture.denylist("ClienteConfidencial\n");
    fixture.write(
        "notas/entrega.md",
        b"linea publica\nreporte de ClienteConfidencial listo\n",
    );

    let output = run(&args_of(&scan_args(&denylist, fixture.path())));
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));

    let combined = format!("{}{}", stdout(&output), stderr(&output));
    assert!(combined.contains("C***l"), "{combined}");
    assert!(combined.contains("notas/entrega.md"), "{combined}");
    assert!(combined.contains("línea 2"), "{combined}");
    assert!(
        !combined.contains("ClienteConfidencial"),
        "la salida filtró el término: {combined}"
    );
}

#[test]
fn json_report_is_valid_and_masked() {
    let fixture = Fixture::new();
    let denylist = fixture.denylist("ClienteConfidencial\nProyectoInternoX\n");
    fixture.write("a.md", b"ClienteConfidencial");
    fixture.write("b.txt", b"ProyectoInternoX y algo mas");

    let mut values = scan_args(&denylist, fixture.path());
    values.push("--json".to_string());
    let output = run(&args_of(&values));
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));

    let body = stdout(&output);
    assert!(!body.contains("ClienteConfidencial"), "{body}");
    assert!(!body.contains("ProyectoInternoX"), "{body}");

    let parsed: serde_json::Value =
        serde_json::from_str(&body).expect("la salida --json debe ser JSON válido");
    assert_eq!(parsed["clean"], serde_json::Value::Bool(false));
    assert_eq!(parsed["denylist_entries"], 2);
    assert_eq!(parsed["scanned_files"], 2);

    let findings = parsed["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 2);
    let masked: Vec<&str> = findings
        .iter()
        .map(|finding| finding["masked"].as_str().unwrap())
        .collect();
    assert!(masked.contains(&"C***l"));
    assert!(masked.contains(&"P***X"));
    for finding in findings {
        assert_eq!(finding["kind"], "text");
    }
}

#[test]
fn recursion_respects_gitignore() {
    let fixture = Fixture::new();
    let denylist = fixture.write("denylist/terminos.txt", b"ClienteConfidencial\n");
    fixture.write(".gitignore", b"privado/\n*.tmp\n");
    fixture.write("publico/index.html", b"<h1>Demo publica</h1>");
    fixture.write("privado/secreto.md", b"ClienteConfidencial");
    fixture.write("borrador.tmp", b"ClienteConfidencial");

    let output = run(&args_of(&scan_args(&denylist, fixture.path())));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));

    // La denylist y su carpeta no cuentan como hallazgos.
    let body = stdout(&output);
    assert!(body.contains("archivos: 1"), "{body}");
}

#[test]
fn detects_terms_across_file_types() {
    let fixture = Fixture::new();
    let denylist = fixture.denylist("ProyectoInternoX\n");
    fixture.write("a.md", b"# nota ProyectoInternoX");
    fixture.write("b.json", br#"{"nombre":"ProyectoInternoX"}"#);
    fixture.write("c.html", b"<p>ProyectoInternoX</p>");
    fixture.write("d.svg", b"<svg><title>ProyectoInternoX</title></svg>");
    fixture.write("e.csv", b"id,nombre\n1,ProyectoInternoX\n");
    fixture.write("f.bin", b"\x00\xffProyectoInternoX\x00");

    let output = run(&args_of(&scan_args(&denylist, fixture.path())));
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));

    let body = stdout(&output);
    for name in ["a.md", "b.json", "c.html", "d.svg", "e.csv", "f.bin"] {
        assert!(body.contains(name), "falta {name} en:\n{body}");
    }
    assert!(!body.contains("ProyectoInternoX"), "{body}");
}

#[test]
fn scans_exif_metadata_of_synthetic_image() {
    let fixture = Fixture::new();
    let denylist = fixture.denylist("ClienteConfidencial\n");
    let image = jpeg_with_metadata();
    let path = fixture.write("media/foto.jpg", &image);

    let output = run(&args_of(&scan_args(&denylist, fixture.path())));
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));

    let body = stdout(&output);
    assert!(body.contains("[exif]"), "{body}");
    assert!(body.contains("metadato sensible presente: Make"), "{body}");
    assert!(
        body.contains("metadato sensible presente: Artist"),
        "{body}"
    );
    assert!(body.contains("GPS presente"), "{body}");
    assert!(
        body.contains("coincidencia en metadato EXIF: Artist"),
        "{body}"
    );
    assert!(!body.contains("ClienteConfidencial"), "{body}");

    // La imagen sigue siendo válida antes de limpiarla.
    assert_eq!(
        image::load_from_memory_with_format(&fs::read(&path).unwrap(), image::ImageFormat::Jpeg)
            .unwrap()
            .width(),
        8
    );
}

#[test]
fn strip_exif_removes_payload_and_keeps_image_decodable() {
    let fixture = Fixture::new();
    let denylist = fixture.denylist("ClienteConfidencial\nSyntheticCam\n");
    let image = jpeg_with_metadata();
    let path = fixture.write("foto.jpg", &image);
    assert!(image.windows(6).any(|window| window == b"Exif\0\0"));

    let mut values = scan_args(&denylist, &path);
    values.push("--strip-exif".to_string());
    let output = run(&args_of(&values));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("metadatos eliminados"),
        "{}",
        stdout(&output)
    );

    let stripped = fs::read(&path).unwrap();
    assert!(!stripped.windows(6).any(|window| window == b"Exif\0\0"));
    assert!(!stripped.windows(9).any(|window| window == b"Synthetic"));
    assert!(!stripped.windows(12).any(|window| window == b"ClienteConfi"));

    let decoded = image::load_from_memory_with_format(&stripped, image::ImageFormat::Jpeg).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (8, 8));

    // Un segundo escaneo queda limpio.
    let rescan = run(&args_of(&scan_args(&denylist, &path)));
    assert_eq!(rescan.status.code(), Some(0), "{}", stderr(&rescan));
}

#[test]
fn strip_exif_supports_png_and_keeps_it_decodable() {
    let fixture = Fixture::new();
    let denylist = fixture.denylist("ClienteConfidencial\n");
    let png = png_with_exif_chunk();
    let path = fixture.write("captura.png", &png);
    let before = fs::read(&path).unwrap();
    assert!(before.windows(4).any(|window| window == b"eXIf"));

    let mut values = scan_args(&denylist, &path);
    values.push("--strip-exif".to_string());
    let output = run(&args_of(&values));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));

    let after = fs::read(&path).unwrap();
    assert!(!after.windows(4).any(|window| window == b"eXIf"));
    let decoded = image::load_from_memory_with_format(&after, image::ImageFormat::Png).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (8, 8));
}

#[test]
fn strip_exif_rejects_directories_and_unknown_formats() {
    let fixture = Fixture::new();
    let denylist = fixture.denylist("ClienteConfidencial\n");

    let mut directory_values = scan_args(&denylist, fixture.path());
    directory_values.push("--strip-exif".to_string());
    let directory_output = run(&args_of(&directory_values));
    assert_eq!(directory_output.status.code(), Some(2));

    let gif = fixture.write("animacion.gif", b"GIF89a....");
    let mut file_values = scan_args(&denylist, &gif);
    file_values.push("--strip-exif".to_string());
    let file_output = run(&args_of(&file_values));
    assert_eq!(file_output.status.code(), Some(2));
    assert!(
        stderr(&file_output).contains("no soportado"),
        "{}",
        stderr(&file_output)
    );
}

#[test]
fn video_without_ffprobe_fails_closed() {
    let fixture = Fixture::new();
    let denylist = fixture.denylist("ClienteConfidencial\n");
    fixture.write("demo.mp4", b"\x00\x00\x00\x18ftypmp42");

    let output = run_with_env(
        &args_of(&scan_args(&denylist, fixture.path())),
        &[("CLOAK_FFPROBE", "herramienta-que-no-existe-cloak")],
    );
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(stderr(&output).contains("ffprobe"), "{}", stderr(&output));
}

#[test]
fn video_without_ffprobe_in_single_file_target_fails_closed() {
    let fixture = Fixture::new();
    let denylist = fixture.denylist("ClienteConfidencial\n");
    let video = fixture.write("clip.mov", b"\x00\x00\x00\x14ftypqt  ");

    let output = run_with_env(
        &args_of(&scan_args(&denylist, &video)),
        &[("CLOAK_FFPROBE", "herramienta-que-no-existe-cloak")],
    );
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
}

#[test]
fn audited_video_with_real_ffprobe_is_blocked_by_metadata() {
    if !tools_available() {
        if std::env::var("CLOAK_SCAN_REQUIRE_TOOLS").is_ok() {
            panic!("CLOAK_SCAN_REQUIRE_TOOLS=1 exige ffmpeg y ffprobe en PATH");
        }
        eprintln!(
            "AVISO: ffmpeg/ffprobe no disponibles; se omite la prueba de video real \
             (obligatoria en CI con CLOAK_SCAN_REQUIRE_TOOLS=1)"
        );
        return;
    }

    let fixture = Fixture::new();
    let denylist = fixture.denylist("ClienteConfidencial\nSyntheticCam\n");
    let video = fixture.path().join("demo.mp4");

    let status = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=32x32:d=1",
            "-c:v",
            "mpeg4",
            "-metadata",
            "title=SyntheticCam demo",
        ])
        .arg(&video)
        .status()
        .expect("no se pudo ejecutar ffmpeg");
    assert!(status.success(), "ffmpeg no generó el video de prueba");

    let output = run(&args_of(&scan_args(&denylist, &video)));
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));

    let body = stdout(&output);
    assert!(body.contains("[video]"), "{body}");
    assert!(body.contains("format.tags"), "{body}");
    assert!(body.contains("S***m"), "{body}");
    assert!(!body.contains("SyntheticCam demo"), "{body}");
    assert!(!body.contains("ClienteConfidencial"), "{body}");

    // La misma imagen sin términos prohibidos queda limpia.
    let clean_denylist = fixture.write("limpia.txt", b"TerminoQueNoAparece\n");
    let clean = run(&args_of(&scan_args(&clean_denylist, &video)));
    assert_eq!(clean.status.code(), Some(0), "{}", stderr(&clean));
}

fn tools_available() -> bool {
    ["ffmpeg", "ffprobe"].iter().all(|tool| {
        Command::new(tool)
            .arg("-version")
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
    })
}

// ---------------------------------------------------------------------------
// Constructores de imágenes sintéticas
// ---------------------------------------------------------------------------

fn base_jpeg() -> Vec<u8> {
    let image = image::RgbImage::from_pixel(8, 8, image::Rgb([220, 30, 30]));
    let mut buffer = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut buffer), image::ImageFormat::Jpeg)
        .expect("no se pudo codificar el JPEG sintético");
    buffer
}

fn base_png() -> Vec<u8> {
    let image = image::RgbImage::from_pixel(8, 8, image::Rgb([20, 120, 220]));
    let mut buffer = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut buffer), image::ImageFormat::Png)
        .expect("no se pudo codificar el PNG sintético");
    buffer
}

/// Inserta un segmento APP1 EXIF justo después del marcador SOI.
fn jpeg_with_metadata() -> Vec<u8> {
    let base = base_jpeg();
    let mut payload = b"Exif\0\0".to_vec();
    payload.extend_from_slice(&synthetic_tiff());
    let segment_length = (payload.len() + 2) as u16;

    let mut output = Vec::with_capacity(base.len() + payload.len() + 4);
    output.extend_from_slice(&base[..2]); // SOI
    output.extend_from_slice(&[0xFF, 0xE1]);
    output.extend_from_slice(&segment_length.to_be_bytes());
    output.extend_from_slice(&payload);
    output.extend_from_slice(&base[2..]);
    output
}

/// Inserta un chunk `eXIf` antes del primer `IDAT`.
fn png_with_exif_chunk() -> Vec<u8> {
    let base = base_png();
    let chunk = png_chunk(b"eXIf", &synthetic_tiff());
    let idat_start = find_png_chunk(&base, b"IDAT").expect("PNG sin IDAT");
    let mut output = Vec::with_capacity(base.len() + chunk.len());
    output.extend_from_slice(&base[..idat_start]);
    output.extend_from_slice(&chunk);
    output.extend_from_slice(&base[idat_start..]);
    output
}

fn find_png_chunk(png: &[u8], kind: &[u8; 4]) -> Option<usize> {
    let mut cursor = 8;
    while cursor + 12 <= png.len() {
        let length = u32::from_be_bytes([
            png[cursor],
            png[cursor + 1],
            png[cursor + 2],
            png[cursor + 3],
        ]) as usize;
        if &png[cursor + 4..cursor + 8] == kind {
            return Some(cursor);
        }
        cursor += 12 + length;
    }
    None
}

fn png_chunk(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut chunk = Vec::new();
    chunk.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    chunk.extend_from_slice(kind);
    chunk.extend_from_slice(payload);
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(kind);
    hasher.update(payload);
    chunk.extend_from_slice(&hasher.finalize().to_be_bytes());
    chunk
}

/// TIFF EXIF sintético (little endian) con Make, Artist y un IFD GPS.
fn synthetic_tiff() -> Vec<u8> {
    const IFD0_OFFSET: u32 = 8;
    const MAKE_OFFSET: u32 = 50;
    const ARTIST_OFFSET: u32 = 63;
    const GPS_IFD_OFFSET: u32 = 83;
    const GPS_RATIONALS_OFFSET: u32 = 113;

    let make = b"SyntheticCam\0";
    let artist = b"ClienteConfidencial\0";
    assert_eq!(make.len(), 13);
    assert_eq!(artist.len(), 20);

    let mut tiff: Vec<u8> = Vec::new();
    // Cabecera TIFF.
    tiff.extend_from_slice(b"II");
    tiff.extend_from_slice(&42u16.to_le_bytes());
    tiff.extend_from_slice(&IFD0_OFFSET.to_le_bytes());

    // IFD0 con 3 entradas.
    tiff.extend_from_slice(&3u16.to_le_bytes());
    // Make (ASCII, 13 bytes)
    push_entry(&mut tiff, 0x010F, 2, 13, MAKE_OFFSET);
    // Artist (ASCII, 19 bytes)
    push_entry(&mut tiff, 0x013B, 2, artist.len() as u32, ARTIST_OFFSET);
    // GPSInfoIFDPointer (LONG, inline)
    push_entry(&mut tiff, 0x8825, 4, 1, GPS_IFD_OFFSET);
    tiff.extend_from_slice(&0u32.to_le_bytes()); // siguiente IFD

    assert_eq!(tiff.len(), MAKE_OFFSET as usize);
    tiff.extend_from_slice(make);
    assert_eq!(tiff.len(), ARTIST_OFFSET as usize);
    tiff.extend_from_slice(artist);
    assert_eq!(tiff.len(), GPS_IFD_OFFSET as usize);

    // IFD GPS con 2 entradas.
    tiff.extend_from_slice(&2u16.to_le_bytes());
    // GPSLatitudeRef = "N"
    tiff.extend_from_slice(&0x0001u16.to_le_bytes());
    tiff.extend_from_slice(&2u16.to_le_bytes());
    tiff.extend_from_slice(&2u32.to_le_bytes());
    tiff.extend_from_slice(b"N\0\0\0");
    // GPSLatitude (RATIONAL x3)
    push_entry(&mut tiff, 0x0002, 5, 3, GPS_RATIONALS_OFFSET);
    tiff.extend_from_slice(&0u32.to_le_bytes());
    assert_eq!(tiff.len(), GPS_RATIONALS_OFFSET as usize);

    for value in [40u32, 25, 30] {
        tiff.extend_from_slice(&value.to_le_bytes());
        tiff.extend_from_slice(&1u32.to_le_bytes());
    }
    tiff
}

fn push_entry(out: &mut Vec<u8>, tag: u16, field_type: u16, count: u32, value: u32) {
    out.extend_from_slice(&tag.to_le_bytes());
    out.extend_from_slice(&field_type.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&value.to_le_bytes());
}
