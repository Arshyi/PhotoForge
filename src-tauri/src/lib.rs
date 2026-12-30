// Public so the integration tests can drive the real Tauri command boundary —
// dispatch, argument deserialization, and managed state — instead of calling the
// underlying Rust functions directly. Nothing outside the app consumes them.
pub mod application;
pub mod clipboard;
pub mod close_log;
pub mod color;
pub mod color_management;
pub mod commands;
pub mod components;
pub mod domain;
pub mod error;
#[cfg(feature = "gpu")]
pub mod gpu;
mod image_processing;
/// Optional local neural inference. Present in every build; the runtime and any
/// models are separately optional, and the editor is complete without both.
pub mod inference;
/// Text shaping and glyph outlines, drawn through the vector rasteriser above.
pub mod text;
/// Vector geometry: paths, semantic shapes and float-coverage rasterisation.
pub mod vector;
pub use image_processing::high_precision;
/// Fixtures and metrics are public so benchmarks and integration tests can
/// score restoration against known-clean images rather than against opinion.
pub use image_processing::{fixtures, kernels as image_processing_kernels, metrics};
pub mod infrastructure;
pub mod layers;
pub mod mask;
pub mod metadata;
mod network_policy;
/// The operation registry and transaction engine: the one path by which a plugin, a
/// macro, a workflow, a planner or a batch run edits a document.
pub mod openexr;
pub mod operations;
pub mod orientation;
pub mod pixel;
/// Plugins: filters in a WebAssembly sandbox, declarative commands and panels, and the
/// package format that carries them.
pub mod plugins;
/// Reading Photoshop (PSD / PSB) documents, bounded and structural.
pub mod psd;
pub mod raw;
pub mod resources;
/// Bounded reads of image sources, and the provenance of what was read.
pub mod source;
pub mod svg;
/// Reading and writing TIFF pictures, bounded, with no TIFF library.
pub mod tiff;

use application::AppState;
use commands::{
    analyze_image, apply_operations_to_layer, apply_transaction, cancel_batch,
    cancel_inference_run, cancel_mask_operation, cancel_ollama_plan, clear_render_cache,
    color_range_selection, compare_planners, compose_selection_masks, create_layer_mask,
    create_layer_pixels, create_point_operation, default_render_cache_budget, develop_raw_layer,
    discard_recovery_snapshot, discover_models, document_plugin_status, export_developed_png16,
    export_image, export_layer_composite, export_macro, export_mask_file, export_mask_png,
    export_raw_layer_png16, export_with_profile, export_workflow, export_workspace_settings,
    flatten_layer_document, generate_edit_plan, generate_histogram, generate_ollama_plan,
    get_batch_status, get_component_diagnostics, get_component_snapshot, get_mask_progress,
    get_ollama_diagnostics, get_render_backend_mode, import_inference_model, import_layer_image,
    import_macro, import_mask_file, import_mask_png, import_workflow, inference_run_progress,
    inference_status, inspect_document_fonts, inspect_image_pixel, inspect_plugin_package,
    inspect_raw, inspect_selection_mask, install_plugin_package, layer_document_revision,
    layer_mask_from_selection, layer_store_report, list_operations, list_plugins,
    list_recovery_snapshots, list_system_fonts, load_layer_project, magic_wand_selection,
    measure_component_performance, merge_layer_pixels, open_image, open_inference_result,
    open_raw_image, open_raw_layer, plan_layer_workflow, plan_transaction,
    plugin_remembered_values, preview_batch_workflow, rasterize_layer_transform,
    rasterize_selection, rasterize_semantic_layer, raw_region_on_picture, refine_selection_mask,
    refresh_ollama_models, relink_raw_source, remap_selection_masks, remember_plugin_values,
    remove_inference_model, remove_plugin, remove_plugin_version, render_diagnostics,
    render_layer_composite, render_layer_thumbnail, render_preview, restore_recovery_snapshot,
    retain_layer_pixels, run_inference_model, run_plugin_command, save_layer_project, scan_plugins,
    select_planner_provider, select_restoration_engine, select_subject, selection_from_layer_mask,
    set_plugin_enabled, set_plugin_grants, set_render_backend_mode, set_render_cache_budget,
    start_batch_workflow, test_ollama_connection, test_plugin, transform_selection_mask,
    update_component_configuration, validate_guided_plan, validate_layer_document,
    validate_mask_snapshot, validate_ollama_json, validate_plugin_manifest,
    validate_shortcut_bindings, validate_workflow_json, validate_workspace_layout,
    verify_raw_source, write_recovery_snapshot,
};

/// Registers the commands that install and run a local model, with the two that
/// open a picture to run it on, so integration tests can drive a run through the
/// real IPC boundary. The shipped binary registers them in `run`.
#[doc(hidden)]
pub fn register_inference_commands<R: tauri::Runtime>(
    builder: tauri::Builder<R>,
) -> tauri::Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        open_image,
        import_layer_image,
        import_inference_model,
        inference_status,
        run_inference_model,
        open_inference_result,
        inference_run_progress,
        cancel_inference_run,
        select_subject
    ])
}

/// Registers the commands of the RAW flow — probe, preview, open (whole or as a
/// region), develop, verify, relink — so integration tests can drive an oversized
/// sensor through the real IPC boundary. The shipped binary registers its commands
/// in `run` and never calls this.
#[doc(hidden)]
pub fn register_raw_flow_commands<R: tauri::Runtime>(
    builder: tauri::Builder<R>,
) -> tauri::Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        inspect_raw,
        open_raw_layer,
        develop_raw_layer,
        verify_raw_source,
        relink_raw_source,
        export_raw_layer_png16,
        raw_region_on_picture,
        open_raw_image,
        export_image,
        export_layer_composite,
        probe_image_source,
        source_preview_image,
        cancel_source_preview
    ])
}
use commands::{
    cancel_source_preview, inspect_source_origin, open_image_selection, probe_image_source,
    source_preview_image,
};

/// Registers the operation commands, so integration tests can drive a transaction
/// through the real IPC boundary. The shipped binary registers them in `run`.
#[doc(hidden)]
pub fn register_operation_commands<R: tauri::Runtime>(
    builder: tauri::Builder<R>,
) -> tauri::Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        apply_transaction,
        plan_transaction,
        list_operations,
        layer_document_revision,
        import_macro,
        export_macro
    ])
}

/// Registers the plugin commands, the transaction command they run through, and the
/// rest of what an end-to-end plugin test needs. The shipped binary registers them in
/// `run`.
#[doc(hidden)]
pub fn register_plugin_commands<R: tauri::Runtime>(
    builder: tauri::Builder<R>,
) -> tauri::Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        list_plugins,
        inspect_plugin_package,
        install_plugin_package,
        set_plugin_enabled,
        set_plugin_grants,
        remove_plugin,
        remove_plugin_version,
        test_plugin,
        document_plugin_status,
        plugin_remembered_values,
        run_plugin_command,
        apply_transaction,
        render_layer_composite,
        export_layer_composite,
        flatten_layer_document,
        merge_layer_pixels,
        save_layer_project,
        load_layer_project,
        create_blank_layer_document,
        import_psd_document,
        import_svg_document,
        import_exr_document,
        import_tiff_document,
        export_psd_document,
        export_svg_document,
        export_exr_document
    ])
}

use commands::{
    clipboard_has_image, convert_layers_to_smart_object, copy_to_clipboard,
    create_blank_layer_document, export_exr_document, export_psd_document, export_svg_document,
    import_exr_document, import_psd_document, import_smart_object, import_svg_document,
    import_tiff_document, inspect_smart_links, open_clipboard_image, paste_clipboard_image,
    relink_smart_source, resource_status, set_memory_budget, update_smart_source,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .setup(|app| {
            // Measured before the first window exists, so that nothing is ever
            // admitted against the unmeasured fallback in a real session.
            resources::refresh(&resources::memory::OsProbe);
            network_policy::create_main_window(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            open_image,
            apply_transaction,
            plan_transaction,
            list_operations,
            layer_document_revision,
            import_macro,
            export_macro,
            list_plugins,
            inspect_plugin_package,
            install_plugin_package,
            set_plugin_enabled,
            set_plugin_grants,
            remove_plugin,
            remove_plugin_version,
            test_plugin,
            document_plugin_status,
            plugin_remembered_values,
            remember_plugin_values,
            run_plugin_command,
            create_blank_layer_document,
            import_psd_document,
            import_svg_document,
            import_exr_document,
            import_tiff_document,
            export_psd_document,
            export_svg_document,
            export_exr_document,
            copy_to_clipboard,
            paste_clipboard_image,
            open_clipboard_image,
            close_log::note_close_decision,
            clipboard_has_image,
            render_preview,
            analyze_image,
            get_component_snapshot,
            get_component_diagnostics,
            measure_component_performance,
            select_planner_provider,
            select_restoration_engine,
            update_component_configuration,
            discover_models,
            scan_plugins,
            validate_plugin_manifest,
            generate_edit_plan,
            validate_guided_plan,
            test_ollama_connection,
            refresh_ollama_models,
            generate_ollama_plan,
            cancel_ollama_plan,
            validate_ollama_json,
            compare_planners,
            get_ollama_diagnostics,
            render_diagnostics,
            inference_status,
            import_inference_model,
            remove_inference_model,
            run_inference_model,
            open_inference_result,
            inference_run_progress,
            cancel_inference_run,
            get_render_backend_mode,
            set_render_backend_mode,
            clear_render_cache,
            set_render_cache_budget,
            default_render_cache_budget,
            export_image,
            export_developed_png16,
            generate_histogram,
            inspect_image_pixel,
            inspect_raw,
            open_raw_image,
            open_raw_layer,
            develop_raw_layer,
            verify_raw_source,
            relink_raw_source,
            export_raw_layer_png16,
            raw_region_on_picture,
            create_point_operation,
            validate_workflow_json,
            import_workflow,
            export_workflow,
            export_workspace_settings,
            preview_batch_workflow,
            start_batch_workflow,
            get_batch_status,
            cancel_batch,
            validate_workspace_layout,
            validate_shortcut_bindings,
            export_with_profile,
            rasterize_selection,
            transform_selection_mask,
            magic_wand_selection,
            select_subject,
            color_range_selection,
            compose_selection_masks,
            remap_selection_masks,
            refine_selection_mask,
            cancel_mask_operation,
            get_mask_progress,
            inspect_selection_mask,
            validate_mask_snapshot,
            import_mask_file,
            export_mask_file,
            import_mask_png,
            export_mask_png,
            render_layer_composite,
            export_layer_composite,
            import_layer_image,
            create_layer_pixels,
            merge_layer_pixels,
            flatten_layer_document,
            rasterize_layer_transform,
            rasterize_semantic_layer,
            resource_status,
            set_memory_budget,
            probe_image_source,
            source_preview_image,
            cancel_source_preview,
            inspect_source_origin,
            open_image_selection,
            list_system_fonts,
            inspect_document_fonts,
            convert_layers_to_smart_object,
            import_smart_object,
            inspect_smart_links,
            relink_smart_source,
            update_smart_source,
            apply_operations_to_layer,
            render_layer_thumbnail,
            layer_mask_from_selection,
            selection_from_layer_mask,
            create_layer_mask,
            validate_layer_document,
            retain_layer_pixels,
            layer_store_report,
            save_layer_project,
            load_layer_project,
            write_recovery_snapshot,
            list_recovery_snapshots,
            restore_recovery_snapshot,
            discard_recovery_snapshot,
            plan_layer_workflow
        ])
        .run(tauri::generate_context!())
        .expect("PhotoForge failed to start");
}
