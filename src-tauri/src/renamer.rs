use crate::db::{self, RenamedFile};
use std::path::Path;

/// Formats the sequential number with dynamic digit count
/// - 1-99: 2 digits (01, 02, ..., 99)
/// - 100-999: 3 digits (100, 101, ..., 999)
/// - 1000+: 4+ digits (1000, 1001, ...)
pub fn format_number(number: i64) -> String {
    if number < 100 {
        format!("{:02}", number)
    } else if number < 1000 {
        format!("{:03}", number)
    } else if number < 10000 {
        format!("{:04}", number)
    } else if number < 100000 {
        format!("{:05}", number)
    } else {
        format!("{}", number)
    }
}

/// Generates the new filename with prefix and sequential number, keeping the original name
/// Example: video.mp4 -> 01_video.mp4 (no prefix) or DOC_01_video.mp4 (with prefix)
pub fn generate_new_name(original_name: &str, prefix: &str, number: i64) -> String {
    let formatted_number = format_number(number);

    // Build the new name keeping the original filename
    if prefix.is_empty() {
        format!("{}_{}", formatted_number, original_name)
    } else {
        format!("{}{}_{}", prefix, formatted_number, original_name)
    }
}

/// Renames a file and moves it to the output folder
pub fn rename_file(
    source_path: &Path,
    output_folder: &str,
    prefix: &str,
    number: i64,
) -> Result<RenamedFile, String> {
    // Validate source file exists
    if !source_path.exists() {
        return Err(format!(
            "Arquivo fonte não encontrado: {}",
            source_path.display()
        ));
    }

    // Get original filename
    let original_name = source_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "Nome do arquivo inválido".to_string())?;

    // Generate new filename
    let new_name = generate_new_name(original_name, prefix, number);

    // Determine output path
    let output_path = if output_folder.is_empty() {
        source_path
            .parent()
            .unwrap_or(Path::new("."))
            .join(&new_name)
    } else {
        Path::new(output_folder).join(&new_name)
    };

    // Create output directory if it doesn't exist
    if let Some(parent) = output_path.parent() {
        if !parent.exists() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Erro ao criar diretório de saída: {}", e))?;
        }
    }

    // Check if destination already exists
    if output_path.exists() {
        return Err(format!(
            "Arquivo de destino já existe: {}",
            output_path.display()
        ));
    }

    // Move the file
    std::fs::rename(source_path, &output_path)
        .map_err(|e| format!("Erro ao renomear arquivo: {}", e))?;

    // Save to database
    let renamed_file = db::save_renamed_file(
        original_name,
        &new_name,
        &source_path.to_string_lossy(),
        &output_path.to_string_lossy(),
    )
    .map_err(|e| format!("Erro ao salvar no banco de dados: {}", e))?;

    // Update current number
    db::update_current_number(number + 1)
        .map_err(|e| format!("Erro ao atualizar contador: {}", e))?;

    // Log the rename
    db::log_event(
        "INFO",
        &format!("Arquivo renomeado: {} → {}", original_name, new_name),
    )
    .ok();

    Ok(renamed_file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_number() {
        assert_eq!(format_number(1), "01");
        assert_eq!(format_number(9), "09");
        assert_eq!(format_number(10), "10");
        assert_eq!(format_number(99), "99");
        assert_eq!(format_number(100), "100");
        assert_eq!(format_number(999), "999");
        assert_eq!(format_number(1000), "1000");
        assert_eq!(format_number(9999), "9999");
        assert_eq!(format_number(10000), "10000");
    }

    #[test]
    fn test_generate_new_name() {
        // With prefix - keeps original name
        assert_eq!(generate_new_name("document.pdf", "DOC_", 1), "DOC_01_document.pdf");
        assert_eq!(generate_new_name("image.png", "IMG_", 100), "IMG_100_image.png");
        assert_eq!(generate_new_name("video.mp4", "VID_", 5), "VID_05_video.mp4");
        
        // Without prefix - only number + original name
        assert_eq!(generate_new_name("video.mp4", "", 1), "01_video.mp4");
        assert_eq!(generate_new_name("document.pdf", "", 100), "100_document.pdf");
    }
}

