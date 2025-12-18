fn main() -> Result<(), Box<dyn std::error::Error>> {
    tonic_prost_build::configure()
        .build_client(true)
        .type_attribute(
            ".", // applies to all structs
            "#[derive(serde::Serialize, serde::Deserialize)] #[serde(rename_all = \"snake_case\")]",
        )
        .compile_protos(
            &[
                "api/protos/common/v1/types.proto",
                "api/protos/auth/v1/device.proto",
                "api/protos/command/v1/command.proto",
                "api/protos/data/v1/location.proto",
            ],
            &["."],
        )?;
    Ok(())
}
