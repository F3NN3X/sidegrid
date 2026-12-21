//! The messages of the Stream Deck app's virtual decks, by hand with prost: only what is sent or read here. The numbers are the app's
//! own, and what is not known here is skipped when it is read.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, prost::Enumeration)]
#[repr(i32)]
pub enum ImageFormat {
    Lzf = 0,
    Lzfse = 1,
    Lz4 = 2,
    Bmp = 3,
    Jpg = 4,
    Png = 5,
    Invalid = 100,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Size {
    #[prost(uint32, tag = "1")]
    pub width: u32,
    #[prost(uint32, tag = "2")]
    pub height: u32,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Image {
    #[prost(enumeration = "ImageFormat", tag = "1")]
    pub format: i32,
    #[prost(int32, tag = "2")]
    pub r#type: i32,
    #[prost(message, optional, tag = "3")]
    pub size: Option<Size>,
    #[prost(uint32, tag = "4")]
    pub row_bytes: u32,
    #[prost(bytes = "vec", tag = "5")]
    pub image: Vec<u8>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct ClientInformation {
    #[prost(string, tag = "1")]
    pub name: String,
    #[prost(string, tag = "2")]
    pub user_agent: String,
    #[prost(uint32, tag = "3")]
    pub protocol_version: u32,
    #[prost(string, tag = "4")]
    pub device_model: String,
    #[prost(string, tag = "5")]
    pub os_name: String,
    #[prost(string, tag = "6")]
    pub os_version: String,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct HelloFromClient {
    #[prost(bytes = "vec", tag = "1")]
    pub public_key: Vec<u8>,
    #[prost(message, optional, tag = "2")]
    pub client_information: Option<ClientInformation>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Authenticate {
    #[prost(uint32, tag = "1")]
    pub request_id: u32,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct KeypadConfig {
    #[prost(enumeration = "ImageFormat", repeated, tag = "1")]
    pub supported_icon_image_formats: Vec<i32>,
    #[prost(message, optional, tag = "2")]
    pub icon_size: Option<Size>,
    #[prost(message, optional, tag = "3")]
    pub pressed_icon_size: Option<Size>,
    #[prost(bool, tag = "4")]
    pub high_dpi: bool,
    #[prost(bool, tag = "5")]
    pub overscale: bool,
    #[prost(message, optional, tag = "6")]
    pub layout_crop: Option<Size>,
    #[prost(bool, tag = "7")]
    pub enable_context_api: bool,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct UpdateKeypadConfig {
    #[prost(message, optional, tag = "1")]
    pub icon_size: Option<Size>,
    #[prost(message, optional, tag = "2")]
    pub pressed_icon_size: Option<Size>,
    #[prost(bool, tag = "3")]
    pub high_dpi: bool,
    #[prost(message, optional, tag = "4")]
    pub layout_crop: Option<Size>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Error {
    #[prost(uint32, tag = "1")]
    pub request_id: u32,
    #[prost(int32, tag = "2")]
    pub code: i32,
    #[prost(string, tag = "3")]
    pub reason: String,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Ok {
    #[prost(uint32, tag = "1")]
    pub request_id: u32,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct VirtualDevice {
    #[prost(string, tag = "1")]
    pub id: String,
    #[prost(string, tag = "2")]
    pub name: String,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct CreateVirtualDevice {
    #[prost(uint32, tag = "1")]
    pub request_id: u32,
    #[prost(string, tag = "2")]
    pub name: String,
    #[prost(message, optional, tag = "3")]
    pub keypad_config: Option<KeypadConfig>,
    #[prost(bool, tag = "4")]
    pub skip_uniqueness_of_name_validation: bool,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct OpenVirtualDevice {
    #[prost(uint32, tag = "1")]
    pub request_id: u32,
    #[prost(string, tag = "2")]
    pub device_id: String,
    #[prost(message, optional, tag = "3")]
    pub keypad_config: Option<KeypadConfig>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct DeleteVirtualDevice {}

#[derive(Clone, PartialEq, prost::Message)]
pub struct VirtualDeviceOpened {
    #[prost(uint32, tag = "1")]
    pub request_id: u32,
    #[prost(message, optional, tag = "2")]
    pub device: Option<VirtualDevice>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct VirtualDeviceList {
    #[prost(message, repeated, tag = "1")]
    pub devices: Vec<VirtualDevice>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct ClientCapabilities {
    #[prost(bool, tag = "1")]
    pub is_user_pro: bool,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct HelloFromServer {
    #[prost(bytes = "vec", tag = "5")]
    pub public_key: Vec<u8>,
    #[prost(bool, tag = "6")]
    pub client_needs_authentication: bool,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Icon {
    #[prost(uint32, tag = "1")]
    pub index: u32,
    #[prost(message, optional, tag = "2")]
    pub image: Option<Image>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct KeyPress {
    #[prost(uint32, tag = "1")]
    pub index: u32,
    #[prost(bool, tag = "2")]
    pub pressed: bool,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct NextPage {}

#[derive(Clone, PartialEq, prost::Message)]
pub struct PreviousPage {}

#[derive(Clone, PartialEq, prost::Message)]
pub struct PageByIndex {
    #[prost(uint32, tag = "1")]
    pub index: u32,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Action {
    #[prost(uint32, tag = "1")]
    pub index: u32,
    #[prost(string, tag = "2")]
    pub title: String,
    #[prost(string, tag = "3")]
    pub name: String,
    #[prost(string, tag = "4")]
    pub category: String,
    #[prost(string, tag = "5")]
    pub shortcut_id: String,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct Context {
    #[prost(string, tag = "1")]
    pub profile_id: String,
    #[prost(uint32, tag = "2")]
    pub total_pages: u32,
    #[prost(uint32, tag = "3")]
    pub current_page: u32,
    #[prost(message, repeated, tag = "4")]
    pub actions: Vec<Action>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct ContextUpdate {
    #[prost(string, tag = "1")]
    pub profile_id: String,
    #[prost(message, repeated, tag = "2")]
    pub replace: Vec<Action>,
    #[prost(uint32, repeated, tag = "3")]
    pub remove: Vec<u32>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct ServerMessage {
    #[prost(
        oneof = "server_message::Payload",
        tags = "1, 2, 10, 20, 21, 30, 31, 40"
    )]
    pub payload: Option<server_message::Payload>,
}

pub mod server_message {
    #[derive(Clone, PartialEq, prost::Oneof)]
    pub enum Payload {
        #[prost(message, tag = "1")]
        Error(super::Error),
        #[prost(message, tag = "2")]
        Ok(super::Ok),
        #[prost(message, tag = "10")]
        Hello(super::HelloFromServer),
        #[prost(message, tag = "20")]
        VirtualDeviceList(super::VirtualDeviceList),
        #[prost(message, tag = "21")]
        VirtualDeviceOpened(super::VirtualDeviceOpened),
        #[prost(message, tag = "30")]
        Context(super::Context),
        #[prost(message, tag = "31")]
        ContextUpdate(super::ContextUpdate),
        #[prost(message, tag = "40")]
        Icon(super::Icon),
    }
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct ClientMessage {
    #[prost(
        oneof = "client_message::Payload",
        tags = "1, 2, 10, 11, 12, 20, 21, 22, 23, 30, 100"
    )]
    pub payload: Option<client_message::Payload>,
}

pub mod client_message {
    #[derive(Clone, PartialEq, prost::Oneof)]
    pub enum Payload {
        #[prost(message, tag = "1")]
        Hello(super::HelloFromClient),
        #[prost(message, tag = "2")]
        Authenticate(super::Authenticate),
        #[prost(message, tag = "10")]
        CreateVirtualDevice(super::CreateVirtualDevice),
        #[prost(message, tag = "11")]
        OpenVirtualDevice(super::OpenVirtualDevice),
        #[prost(message, tag = "12")]
        DeleteVirtualDevice(super::DeleteVirtualDevice),
        #[prost(message, tag = "20")]
        KeyPress(super::KeyPress),
        #[prost(message, tag = "21")]
        NextPage(super::NextPage),
        #[prost(message, tag = "22")]
        PreviousPage(super::PreviousPage),
        #[prost(message, tag = "23")]
        PageByIndex(super::PageByIndex),
        #[prost(message, tag = "30")]
        UpdateKeypadConfig(super::UpdateKeypadConfig),
        #[prost(message, tag = "100")]
        ClientCapabilities(super::ClientCapabilities),
    }
}

pub fn from_us(payload: client_message::Payload) -> ClientMessage {
    ClientMessage {
        payload: Some(payload),
    }
}

/// The side of a key's picture, as it is asked for: that of the largest Stream Deck.
pub const PICTURE: u32 = 144;

fn picture_size() -> Option<Size> {
    Some(Size {
        width: PICTURE,
        height: PICTURE,
    })
}

/// What a deck is opened or made with: pictures in LZ4, which loses nothing, this grid, and its titles and pages told.
pub fn keypad(columns: u32, rows: u32) -> KeypadConfig {
    KeypadConfig {
        supported_icon_image_formats: vec![ImageFormat::Lz4 as i32],
        icon_size: picture_size(),
        pressed_icon_size: picture_size(),
        high_dpi: false,
        overscale: false,
        layout_crop: Some(Size {
            width: columns,
            height: rows,
        }),
        enable_context_api: true,
    }
}

/// Another grid for a deck that is open.
pub fn other_grid(columns: u32, rows: u32) -> UpdateKeypadConfig {
    UpdateKeypadConfig {
        icon_size: picture_size(),
        pressed_icon_size: picture_size(),
        high_dpi: false,
        layout_crop: Some(Size {
            width: columns,
            height: rows,
        }),
    }
}

/// The bytes that code made from the app's own description of its messages writes for the same.
#[test]
fn the_messages_are_written_as_the_app_has_them() {
    use client_message::Payload as Us;
    use prost::Message;
    let hex = |bytes: Vec<u8>| -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() };
    let create = CreateVirtualDevice {
        request_id: 3,
        name: "IPStudio 2".into(),
        keypad_config: Some(keypad(5, 3)),
        skip_uniqueness_of_name_validation: true,
    };
    let press = KeyPress {
        index: 7,
        pressed: true,
    };
    for (payload, bytes) in [
        (Us::Authenticate(Authenticate { request_id: 0 }), "1200"),
        (
            Us::CreateVirtualDevice(create),
            "522d0803120a495053747564696f20321a1b0a010212060890011090011a0608900110900132040805100338012001",
        ),
        (Us::DeleteVirtualDevice(DeleteVirtualDevice {}), "6200"),
        (Us::KeyPress(press), "a2010408071001"),
        (Us::NextPage(NextPage {}), "aa0100"),
        (Us::PreviousPage(PreviousPage {}), "b20100"),
        (Us::PageByIndex(PageByIndex { index: 2 }), "ba01020802"),
        (
            Us::UpdateKeypadConfig(other_grid(4, 2)),
            "f201160a060890011090011206089001109001220408041002",
        ),
    ] {
        assert_eq!(hex(from_us(payload).encode_to_vec()), bytes);
    }
}
