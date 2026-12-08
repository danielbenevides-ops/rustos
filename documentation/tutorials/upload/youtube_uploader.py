#!/usr/bin/env python3
"""
YouTube Upload Automation for RustOS Tutorials
===============================================
Uploads videos to YouTube with metadata, thumbnails, playlists, and scheduling.
Uses YouTube Data API v3 with OAuth 2.0 authentication.
"""

import json
import os
import pickle
import sys
import time
from pathlib import Path
from typing import Dict, List, Any, Optional
from dataclasses import dataclass, asdict
from datetime import datetime, timezone
import yaml
from google.auth.transport.requests import Request
from google.oauth2.credentials import Credentials
from google_auth_oauthlib.flow import InstalledAppFlow
from googleapiclient.discovery import build
from googleapiclient.errors import HttpError
from googleapiclient.http import MediaFileUpload

SCOPES = [
    "https://www.googleapis.com/auth/youtube.upload",
    "https://www.googleapis.com/auth/youtube",
    "https://www.googleapis.com/auth/youtube.force-ssl"
]

@dataclass
class VideoMetadata:
    title: str
    description: str
    tags: List[str]
    category_id: str = "27"  # Education
    privacy_status: str = "unlisted"  # private, unlisted, public
    publish_at: Optional[str] = None  # ISO 8601 format for scheduling
    language: str = "en"
    default_language: str = "en"
    default_audio_language: str = "en"
    license: str = "youtube"
    embeddable: bool = True
    public_stats_viewable: bool = True
    made_for_kids: bool = False
    self_declared_made_for_kids: bool = False
    notify_subscribers: bool = True
    location: Optional[Dict] = None
    recording_date: Optional[str] = None
    thumbnail_path: Optional[str] = None
    playlist_ids: List[str] = None

    def __post_init__(self):
        if self.playlist_ids is None:
            self.playlist_ids = []

@dataclass
class UploadResult:
    video_id: str
    title: str
    status: str
    privacy_status: str
    upload_time: str
    url: str
    error: Optional[str] = None

class YouTubeUploader:
    def __init__(self, config_path: str = None):
        self.config = self._load_config(config_path)
        self.youtube = None
        self._authenticate()
    
    def _load_config(self, config_path: str) -> Dict:
        """Load upload config from pipeline.yaml."""
        if config_path is None:
            config_path = "H:/rustos/documentation/tutorials/config/pipeline.yaml"
        
        with open(config_path) as f:
            pipeline = yaml.safe_load(f)
        
        return pipeline["upload"]
    
    def _authenticate(self):
        """Authenticate with YouTube API using OAuth 2.0."""
        creds = None
        token_file = self.config["youtube"]["token_file"]
        client_secrets = self.config["youtube"]["client_secrets"]
        
        # Load existing token
        if os.path.exists(token_file):
            with open(token_file, "rb") as f:
                creds = pickle.load(f)
        
        # Refresh or get new credentials
        if not creds or not creds.valid:
            if creds and creds.expired and creds.refresh_token:
                creds.refresh(Request())
            else:
                if not os.path.exists(client_secrets):
                    raise FileNotFoundError(f"Client secrets not found: {client_secrets}")
                
                flow = InstalledAppFlow.from_client_secrets_file(client_secrets, SCOPES)
                creds = flow.run_local_server(port=0)
            
            # Save token
            os.makedirs(os.path.dirname(token_file), exist_ok=True)
            with open(token_file, "wb") as f:
                pickle.dump(creds, f)
        
        self.youtube = build("youtube", "v3", credentials=creds)
        print("YouTube API authenticated successfully")
    
    def upload_video(self, video_path: str, metadata: VideoMetadata) -> UploadResult:
        """Upload video to YouTube."""
        if not os.path.exists(video_path):
            raise FileNotFoundError(f"Video not found: {video_path}")
        
        print(f"Uploading: {metadata.title}")
        
        # Prepare request body
        body = {
            "snippet": {
                "title": metadata.title,
                "description": metadata.description,
                "tags": metadata.tags,
                "categoryId": metadata.category_id,
                "defaultLanguage": metadata.default_language,
                "defaultAudioLanguage": metadata.default_audio_language
            },
            "status": {
                "privacyStatus": metadata.privacy_status,
                "license": metadata.license,
                "embeddable": metadata.embeddable,
                "publicStatsViewable": metadata.public_stats_viewable,
                "madeForKids": metadata.made_for_kids,
                "selfDeclaredMadeForKids": metadata.self_declared_made_for_kids,
                "notifySubscribers": metadata.notify_subscribers
            }
        }
        
        if metadata.publish_at:
            body["status"]["publishAt"] = metadata.publish_at
            body["status"]["privacyStatus"] = "private"  # Required for scheduling
        
        if metadata.location:
            body["recordingDetails"] = {
                "location": metadata.location,
                "recordingDate": metadata.recording_date or datetime.now(timezone.utc).isoformat()
            }
        
        # Create media upload
        media = MediaFileUpload(
            video_path,
            chunksize=1024*1024*10,  # 10MB chunks
            resumable=True,
            mimetype="video/mp4"
        )
        
        # Execute upload
        request = self.youtube.videos().insert(
            part=",".join(body.keys()),
            body=body,
            media_body=media
        )
        
        response = self._resumable_upload(request)
        
        video_id = response["id"]
        result = UploadResult(
            video_id=video_id,
            title=metadata.title,
            status=response["status"]["uploadStatus"],
            privacy_status=response["status"]["privacyStatus"],
            upload_time=datetime.now(timezone.utc).isoformat(),
            url=f"https://www.youtube.com/watch?v={video_id}"
        )
        
        print(f"  ✓ Uploaded: {result.url}")
        
        # Upload thumbnail if provided
        if metadata.thumbnail_path and os.path.exists(metadata.thumbnail_path):
            self.upload_thumbnail(video_id, metadata.thumbnail_path)
        
        # Add to playlists
        for playlist_id in metadata.playlist_ids:
            self.add_to_playlist(video_id, playlist_id)
        
        return result
    
    def _resumable_upload(self, request) -> Dict:
        """Handle resumable upload with retries."""
        response = None
        retry = 0
        max_retries = 3
        
        while response is None:
            try:
                status, response = request.next_chunk()
                if status:
                    progress = int(status.progress() * 100)
                    print(f"  Upload progress: {progress}%")
            except HttpError as e:
                if e.resp.status in [500, 502, 503, 504] and retry < max_retries:
                    retry += 1
                    wait_time = 2 ** retry
                    print(f"  Retry {retry}/{max_retries} after {wait_time}s: {e}")
                    time.sleep(wait_time)
                else:
                    raise
            except Exception as e:
                if retry < max_retries:
                    retry += 1
                    wait_time = 2 ** retry
                    print(f"  Retry {retry}/{max_retries} after {wait_time}s: {e}")
                    time.sleep(wait_time)
                else:
                    raise
        
        return response
    
    def upload_thumbnail(self, video_id: str, thumbnail_path: str) -> bool:
        """Upload custom thumbnail."""
        try:
            media = MediaFileUpload(thumbnail_path, mimetype="image/png")
            self.youtube.thumbnails().set(
                videoId=video_id,
                media_body=media
            ).execute()
            print(f"  ✓ Thumbnail uploaded")
            return True
        except HttpError as e:
            print(f"  ✗ Thumbnail upload failed: {e}")
            return False
    
    def add_to_playlist(self, video_id: str, playlist_id: str) -> bool:
        """Add video to playlist."""
        try:
            self.youtube.playlistItems().insert(
                part="snippet",
                body={
                    "snippet": {
                        "playlistId": playlist_id,
                        "resourceId": {
                            "kind": "youtube#video",
                            "videoId": video_id
                        }
                    }
                }
            ).execute()
            print(f"  ✓ Added to playlist: {playlist_id}")
            return True
        except HttpError as e:
            print(f"  ✗ Playlist add failed: {e}")
            return False
    
    def create_playlist(self, title: str, description: str, privacy: str = "public") -> str:
        """Create a new playlist."""
        response = self.youtube.playlists().insert(
            part="snippet,status",
            body={
                "snippet": {
                    "title": title,
                    "description": description
                },
                "status": {
                    "privacyStatus": privacy
                }
            }
        ).execute()
        
        playlist_id = response["id"]
        print(f"Created playlist: {title} ({playlist_id})")
        return playlist_id
    
    def update_video(self, video_id: str, metadata: VideoMetadata) -> bool:
        """Update video metadata."""
        try:
            body = {
                "id": video_id,
                "snippet": {
                    "title": metadata.title,
                    "description": metadata.description,
                    "tags": metadata.tags,
                    "categoryId": metadata.category_id,
                    "defaultLanguage": metadata.default_language
                },
                "status": {
                    "privacyStatus": metadata.privacy_status,
                    "license": metadata.license,
                    "embeddable": metadata.embeddable,
                    "publicStatsViewable": metadata.public_stats_viewable,
                    "madeForKids": metadata.made_for_kids,
                    "selfDeclaredMadeForKids": metadata.self_declared_made_for_kids
                }
            }
            
            self.youtube.videos().update(
                part="snippet,status",
                body=body
            ).execute()
            
            print(f"Updated video: {video_id}")
            return True
        except HttpError as e:
            print(f"Update failed: {e}")
            return False
    
    def get_video(self, video_id: str) -> Dict:
        """Get video details."""
        response = self.youtube.videos().list(
            part="snippet,status,statistics,contentDetails",
            id=video_id
        ).execute()
        
        return response["items"][0] if response["items"] else None
    
    def list_videos(self, playlist_id: str = None, mine: bool = True) -> List[Dict]:
        """List videos from playlist or channel."""
        videos = []
        page_token = None
        
        while True:
            if playlist_id:
                request = self.youtube.playlistItems().list(
                    part="snippet,contentDetails",
                    playlistId=playlist_id,
                    maxResults=50,
                    pageToken=page_token
                )
            else:
                request = self.youtube.search().list(
                    part="snippet",
                    forMine=mine,
                    type="video",
                    maxResults=50,
                    pageToken=page_token,
                    order="date"
                )
            
            response = request.execute()
            
            for item in response["items"]:
                if playlist_id:
                    videos.append({
                        "video_id": item["contentDetails"]["videoId"],
                        "title": item["snippet"]["title"],
                        "published_at": item["snippet"]["publishedAt"]
                    })
                else:
                    videos.append({
                        "video_id": item["id"]["videoId"],
                        "title": item["snippet"]["title"],
                        "published_at": item["snippet"]["publishedAt"]
                    })
            
            page_token = response.get("nextPageToken")
            if not page_token:
                break
        
        return videos

class MetadataBuilder:
    def __init__(self, config_path: str = None):
        self.config = self._load_config(config_path)
        self.templates = self.config["metadata_templates"]
        self.base_tags = self.config["metadata_templates"]["tags"]["base"]
        self.category_tags = self.config["metadata_templates"]["tags"]["category_mapping"]
        self.base_hashtags = self.config["metadata_templates"]["hashtags"]["base"]
        self.category_hashtags = self.config["metadata_templates"]["hashtags"]["category_mapping"]
    
    def _load_config(self, config_path: str) -> Dict:
        if config_path is None:
            config_path = "H:/rustos/documentation/tutorials/config/pipeline.yaml"
        with open(config_path) as f:
            return yaml.safe_load(f)["upload"]
    
    def build_metadata(self, tutorial: Dict, video_path: str, 
                      thumbnail_path: str = None, chapters: List[Dict] = None) -> VideoMetadata:
        """Build complete metadata from tutorial data."""
        category = tutorial.get("category", "getting-started")
        
        # Build description
        description = self._build_description(tutorial, chapters)
        
        # Build tags
        tags = self.base_tags + self.category_tags.get(category, [])
        tags.extend(tutorial.get("tags", []))
        # Deduplicate
        tags = list(dict.fromkeys(tags))[:500]  # YouTube limit
        
        # Build hashtags
        hashtags = self.base_hashtags + self.category_hashtags.get(category, [])
        
        # Add hashtags to description
        description += "\n\n" + " ".join(hashtags)
        
        # Get playlist IDs
        playlist_ids = self._get_playlist_ids(category)
        
        return VideoMetadata(
            title=self._format_title(tutorial),
            description=description,
            tags=tags,
            category_id=self.config["youtube"]["category_id"],
            privacy_status=self.config["youtube"]["default_privacy"],
            publish_at=self.config["youtube"]["publish_at"],
            thumbnail_path=thumbnail_path,
            playlist_ids=playlist_ids,
            recording_date=tutorial.get("recording_date")
        )
    
    def _format_title(self, tutorial: Dict) -> str:
        """Format video title."""
        ep = tutorial.get("episode_number")
        title = tutorial.get("title", "")
        
        if ep:
            return f"RustOS Tutorial #{ep}: {title}"
        return f"RustOS Tutorial: {title}"
    
    def _build_description(self, tutorial: Dict, chapters: List[Dict] = None) -> str:
        """Build video description from template."""
        desc_template = self.templates["description"]
        
        # Chapter timestamps
        chapters_text = ""
        timestamps_text = ""
        
        if chapters:
            for ch in chapters:
                start = ch.get("start_time", 0)
                title = ch.get("title", "")
                time_str = self._format_timestamp(start)
                chapters_text += f"{time_str} - {title}\n"
                timestamps_text += f"{time_str} {title}\n"
        
        description = (
            desc_template["header"] +
            desc_template["body"].format(description=tutorial.get("description", "")) +
            desc_template["chapters"].format(chapters=chapters_text) +
            desc_template["links"] +
            desc_template["footer"].format(timestamps=timestamps_text)
        )
        
        return description
    
    def _format_timestamp(self, seconds: float) -> str:
        """Format seconds as HH:MM:SS."""
        hours = int(seconds // 3600)
        minutes = int((seconds % 3600) // 60)
        secs = int(seconds % 60)
        if hours > 0:
            return f"{hours:02d}:{minutes:02d}:{secs:02d}"
        return f"{minutes:02d}:{secs:02d}"
    
    def _get_playlist_ids(self, category: str) -> List[str]:
        """Get playlist IDs for category."""
        # These would be populated after playlist creation
        playlist_map = {
            "getting-started": "PL_GETTING_STARTED",
            "package-management": "PL_PACKAGES",
            "desktop": "PL_DESKTOP",
            "development": "PL_DEVELOPMENT",
            "administration": "PL_ADMIN",
            "kernel": "PL_KERNEL",
            "containers": "PL_CONTAINERS"
        }
        pid = playlist_map.get(category)
        return [pid] if pid else []


def create_client_secrets_template(output_path: str):
    """Create client_secrets.json template."""
    template = {
        "installed": {
            "client_id": "YOUR_CLIENT_ID.apps.googleusercontent.com",
            "project_id": "rustos-tutorials",
            "auth_uri": "https://accounts.google.com/o/oauth2/auth",
            "token_uri": "https://oauth2.googleapis.com/token",
            "auth_provider_x509_cert_url": "https://www.googleapis.com/oauth2/v1/certs",
            "client_secret": "YOUR_CLIENT_SECRET",
            "redirect_uris": ["http://localhost"]
        }
    }
    
    with open(output_path, "w") as f:
        json.dump(template, f, indent=2)
    
    print(f"Client secrets template created at {output_path}")
    print("Replace YOUR_CLIENT_ID and YOUR_CLIENT_SECRET with actual values from Google Cloud Console")


def main():
    import argparse
    parser = argparse.ArgumentParser(description="Upload videos to YouTube")
    parser.add_argument("video", help="Video file to upload")
    parser.add_argument("--tutorial", help="Tutorial metadata JSON file")
    parser.add_argument("--thumbnail", help="Thumbnail image file")
    parser.add_argument("--chapters", help="Chapters JSON file")
    parser.add_argument("--privacy", choices=["private", "unlisted", "public"], default="unlisted")
    parser.add_argument("--publish-at", help "Schedule publish time (ISO format)")
    parser.add_argument("--create-secrets", help="Create client_secrets.json template")
    args = parser.parse_args()
    
    if args.create_secrets:
        create_client_secrets_template(args.create_secrets)
        return
    
    if not args.tutorial:
        print("Tutorial metadata required (--tutorial)")
        return
    
    with open(args.tutorial) as f:
        tutorial = json.load(f)
    
    chapters = []
    if args.chapters:
        with open(args.chapters) as f:
            chapters = json.load(f)
    
    # Build metadata
    builder = MetadataBuilder()
    metadata = builder.build_metadata(tutorial, args.video, args.thumbnail, chapters)
    
    # Override privacy if specified
    metadata.privacy_status = args.privacy
    if args.publish_at:
        metadata.publish_at = args.publish_at
    
    # Upload
    uploader = YouTubeUploader()
    result = uploader.upload_video(args.video, metadata)
    
    print(f"\nUpload complete!")
    print(f"Video ID: {result.video_id}")
    print(f"URL: {result.url}")
    print(f"Status: {result.status}")

if __name__ == "__main__":
    main()