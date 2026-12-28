/// `cells` with its checksum, as tmux writes a layout.
pub fn layout(cells: &str) -> String {
    format!("{:04x},{cells}", super::checksum(cells))
}
