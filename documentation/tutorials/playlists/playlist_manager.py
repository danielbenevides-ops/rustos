#!/usr/bin/env python3
"""
Playlist Manager for RustOS Tutorials
======================================
Manages YouTube playlists: creation, organization, video ordering,
and series playlist maintenance.
"""

import json
import os
import sys
from pathlib import Path
from typing import Dict, List, Any, Optional
from dataclasses import dataclass, asdict
import yaml
from googleapiclient.discovery import build
from googleapiclient.errors import HttpError
from google.oauth2.credentials import Credentials
from google.auth.transport.requests import Request
import pickle

SCOPES = ["https://www.googleapis.com/auth/youtube.force-ssl"]

@dataclass
class PlaylistConfig:
    id: str
    title: str
    description: str
    privacy: str = "public"  # private, unlisted, public
    videos: List[str] = None  # Video IDs or tutorial IDs
    order: str = "manual"  # manual, sequential, date_newest, date_oldest
    auto_add: bool = False  # Auto-add new videos matching criteria
    auto_add_rules: Dict = None

    def __post_init__(self):
        if self.videos is None:
            self.videos = []
        if self.auto_add_rules is None:
            self.auto_add_rules = {}

class PlaylistManager:
    def __init__(self, config_path: str = None):
        self.config = self._load_config(config_path)
        self.youtube = None
        self._authenticate()
        self.playlists = self._load_playlist_configs()
    
    def _load_config(self, config_path: str) -> Dict:
        if config_path is None:
            config_path = "H:/rustos/documentation/tutorials/config/pipeline.yaml"
        with open(config_path) as f:
            return yaml.safe_load(f)["playlists"]
    
    def _authenticate(self):
        """Authenticate using existing token."""
        token_file = self.config["upload"]["youtube"]["token_file"]
        
        if os.path.exists(token_file):
            with open(token_file, "rb") as f:
                creds = pickle.load(f)
            
            if creds and creds.valid:
                self.youtube = build("youtube", "v3", credentials=creds)
            elif creds and creds.expired and creds.refresh_token:
                creds.refresh(Request())
                self.youtube = build("youtube", "v3", credentials=creds)
        
        if not self.youtube:
            raise RuntimeError("YouTube authentication required. Run youtube_uploader.py first.")
    
    def _load_playlist_configs(self) -> Dict[str, PlaylistConfig]:
        """Load playlist configurations from pipeline.yaml."""
        playlists = {}
        for pl_config in self.config.get("playlists", []):
            pl = PlaylistConfig(
                id=pl_config["id"],
                title=pl_config["title"],
                description=pl_config["description"],
                privacy=pl_config.get("privacy", "public"),
                videos=pl_config.get("videos", []),
                order=pl_config.get("order", "manual"),
                auto_add=pl_config.get("auto_add", False),
                auto_add_rules=pl_config.get("auto_add_rules", {})
            )
            playlists[pl.id] = pl
        return playlists
    
    def create_all_playlists(self) -> Dict[str, str]:
        """Create all configured playlists."""
        results = {}
        
        for pl_id, pl_config in self.playlists.items():
            try:
                existing = self._find_playlist_by_title(pl_config.title)
                if existing:
                    print(f"Playlist exists: {pl_config.title} ({existing})")
                    results[pl_id] = existing
                    # Update video list
                    self._sync_playlist_videos(existing, pl_config)
                else:
                    playlist_id = self._create_playlist(pl_config)
                    results[pl_id] = playlist_id
                    print(f"Created playlist: {pl_config.title} ({playlist_id})")
            except Exception as e:
                print(f"Failed to create playlist {pl_config.title}: {e}")
                results[pl_id] = ""
        
        return results
    
    def _find_playlist_by_title(self, title: str) -> Optional[str]:
        """Find playlist ID by title."""
        request = self.youtube.playlists().list(
            part="snippet",
            mine=True,
            maxResults=50
        )
        
        while request:
            response = request.execute()
            for item in response["items"]:
                if item["snippet"]["title"] == title:
                    return item["id"]
            request = self.youtube.playlists().list_next(request, response)
        
        return None
    
    def _create_playlist(self, pl_config: PlaylistConfig) -> str:
        """Create a new playlist."""
        response = self.youtube.playlists().insert(
            part="snippet,status",
            body={
                "snippet": {
                    "title": pl_config.title,
                    "description": pl_config.description
                },
                "status": {
                    "privacyStatus": pl_config.privacy
                }
            }
        ).execute()
        
        return response["id"]
    
    def _sync_playlist_videos(self, playlist_id: str, pl_config: PlaylistConfig):
        """Sync playlist videos to match config."""
        # Get current videos
        current_videos = self.get_playlist_videos(playlist_id)
        current_ids = [v["video_id"] for v in current_videos]
        
        # Resolve tutorial IDs to video IDs
        target_ids = []
        for vid in pl_config.videos:
            if vid.startswith("PL") or len(vid) == 34:  # Already a playlist/video ID
                target_ids.append(vid)
            else:
                # Look up video ID from tutorial ID
                video_id = self._find_video_by_tutorial_id(vid)
                if video_id:
                    target_ids.append(video_id)
        
        # Add missing videos
        for video_id in target_ids:
            if video_id not in current_ids:
                self.add_to_playlist(video_id, playlist_id)
        
        # Reorder if needed
        if pl_config.order != "manual":
            self.reorder_playlist(playlist_id, pl_config.order)
    
    def _find_video_by_tutorial_id(self, tutorial_id: str) -> Optional[str]:
        """Find video ID by tutorial ID (searches titles)."""
        # Search for video with tutorial ID in title
        request = self.youtube.search().list(
            part="snippet",
            forMine=True,
            type="video",
            q=tutorial_id,
            maxResults=5
        )
        response = request.execute()
        
        for item in response["items"]:
            if tutorial_id in item["snippet"]["title"]:
                return item["id"]["videoId"]
        
        return None
    
    def add_to_playlist(self, video_id: str, playlist_id: str, position: int = None) -> bool:
        """Add video to playlist."""
        try:
            body = {
                "snippet": {
                    "playlistId": playlist_id,
                    "resourceId": {
                        "kind": "youtube#video",
                        "videoId": video_id
                    }
                }
            }
            
            if position is not None:
                body["snippet"]["position"] = position
            
            self.youtube.playlistItems().insert(
                part="snippet",
                body=body
            ).execute()
            
            return True
        except HttpError as e:
            print(f"Add to playlist failed: {e}")
            return False
    
    def remove_from_playlist(self, playlist_item_id: str) -> bool:
        """Remove video from playlist."""
        try:
            self.youtube.playlistItems().delete(id=playlist_item_id).execute()
            return True
        except HttpError as e:
            print(f"Remove from playlist failed: {e}")
            return False
    
    def get_playlist_videos(self, playlist_id: str) -> List[Dict]:
        """Get all videos in a playlist."""
        videos = []
        request = self.youtube.playlistItems().list(
            part="snippet,contentDetails",
            playlistId=playlist_id,
            maxResults=50
        )
        
        while request:
            response = request.execute()
            for item in response["items"]:
                videos.append({
                    "playlist_item_id": item["id"],
                    "video_id": item["contentDetails"]["videoId"],
                    "title": item["snippet"]["title"],
                    "position": item["snippet"]["position"],
                    "added_at": item["snippet"]["publishedAt"]
                })
            request = self.youtube.playlistItems().list_next(request, response)
        
        return videos
    
    def reorder_playlist(self, playlist_id: str, order: str) -> bool:
        """Reorder playlist videos."""
        videos = self.get_playlist_videos(playlist_id)
        
        if order == "date_newest":
            videos.sort(key=lambda v: v["added_at"], reverse=True)
        elif order == "date_oldest":
            videos.sort(key=lambda v: v["added_at"])
        elif order == "sequential":
            # Sort by episode number in title
            def extract_episode(title):
                import re
                match = re.search(r'#?(\d+)', title)
                return int(match.group(1)) if match else 999
            videos.sort(key=lambda v: extract_episode(v["title"]))
        else:
            return False  # Manual order - don't change
        
        # Update positions
        for i, video in enumerate(videos):
            if video["position"] != i:
                try:
                    self.youtube.playlistItems().update(
                        part="snippet",
                        body={
                            "id": video["playlist_item_id"],
                            "snippet": {
                                "playlistId": playlist_id,
                                "resourceId": {
                                    "kind": "youtube#video",
                                    "videoId": video["video_id"]
                                },
                                "position": i
                            }
                        }
                    ).execute()
                except HttpError as e:
                    print(f"Reorder failed for {video['title']}: {e}")
        
        return True
    
    def create_series_playlist(self, series_name: str, tutorial_ids: List[str]) -> str:
        """Create a playlist for a tutorial series."""
        playlist_id = self._create_playlist(PlaylistConfig(
            id=series_name.lower().replace(" ", "-"),
            title=series_name,
            description=f"Complete {series_name} tutorial series",
            privacy="public",
            videos=tutorial_ids,
            order="sequential"
        ))
        
        # Add videos in order
        for i, tut_id in enumerate(tutorial_ids):
            video_id = self._find_video_by_tutorial_id(tut_id)
            if video_id:
                self.add_to_playlist(video_id, playlist_id, position=i)
        
        return playlist_id
    
    def update_playlist_metadata(self, playlist_id: str, title: str = None, 
                                description: str = None, privacy: str = None) -> bool:
        """Update playlist metadata."""
        # Get current
        current = self.youtube.playlists().list(
            part="snippet,status",
            id=playlist_id
        ).execute()
        
        if not current["items"]:
            return False
        
        item = current["items"][0]
        
        if title:
            item["snippet"]["title"] = title
        if description:
            item["snippet"]["description"] = description
        if privacy:
            item["status"]["privacyStatus"] = privacy
        
        try:
            self.youtube.playlists().update(
                part="snippet,status",
                body=item
            ).execute()
            return True
        except HttpError as e:
            print(f"Update playlist failed: {e}")
            return False
    
    def delete_playlist(self, playlist_id: str) -> bool:
        """Delete a playlist."""
        try:
            self.youtube.playlists().delete(id=playlist_id).execute()
            return True
        except HttpError as e:
            print(f"Delete playlist failed: {e}")
            return False
    
    def export_playlist_structure(self, output_path: str):
        """Export current playlist structure to JSON."""
        structure = {}
        
        for pl_id, pl_config in self.playlists.items():
            yt_id = self._find_playlist_by_title(pl_config.title)
            if yt_id:
                videos = self.get_playlist_videos(yt_id)
                structure[pl_id] = {
                    "youtube_id": yt_id,
                    "title": pl_config.title,
                    "description": pl_config.description,
                    "privacy": pl_config.privacy,
                    "order": pl_config.order,
                    "video_count": len(videos),
                    "videos": videos
                }
        
        with open(output_path, "w") as f:
            json.dump(structure, f, indent=2)
        
        print(f"Playlist structure exported to {output_path}")

def create_playlist_strategy_guide(output_path: str):
    """Create playlist strategy documentation."""
    guide = {
        "playlist_types": {
            "category_playlists": {
                "description": "One playlist per tutorial category",
                "examples": [
                    "Getting Started with RustOS",
                    "RustOS Package Management",
                    "RustOS Desktop Experience",
                    "Developing for RustOS",
                    "RustOS System Administration",
                    "RustOS Kernel Internals",
                    "Container Workloads on RustOS"
                ],
                "benefits": ["Easy discovery", "Topic-focused learning", "SEO friendly"]
            },
            "series_playlist": {
                "description": "Complete ordered series for sequential learning",
                "example": "Complete RustOS Tutorial Series",
                "benefits": ["Binge watching", "Progress tracking", "Course-like experience"]
            },
            "difficulty_playlists": {
                "description": "Group by difficulty level",
                "examples": ["RustOS Beginner Tutorials", "RustOS Advanced Tutorials"],
                "benefits": ["Learner self-selection", "Prerequisite clarity"]
            },
            "feature_playlists": {
                "description": "Cross-category feature playlists",
                "examples": ["RustOS Security Features", "RustOS Performance Tuning"],
                "benefits": ["Topic deep-dives", "Cross-selling content"]
            }
        },
        "best_practices": [
            "Keep playlist descriptions keyword-rich for SEO",
            "Use consistent naming: 'RustOS [Topic] Tutorials'",
            "Order videos logically (prerequisites first)",
            "Add new videos to relevant playlists immediately",
            "Create 'Complete Series' playlist for full-course viewers",
            "Use playlist thumbnails for branding",
            "Pin introductory video as playlist trailer",
            "Update playlist descriptions when content changes"
        ],
        "auto_add_rules": {
            "tag_based": "Auto-add videos with specific tags",
            "title_pattern": "Auto-add videos matching title regex",
            "category_based": "Auto-add based on tutorial category metadata"
        }
    }
    
    with open(output_path, "w") as f:
        json.dump(guide, f, indent=2)
    
    print(f"Playlist strategy guide created at {output_path}")

def main():
    import argparse
    parser = argparse.ArgumentParser(description="Manage YouTube playlists")
    parser.add_argument("--create-all", action="store_true", help="Create all configured playlists")
    parser.add_argument("--sync", action="store_true", help="Sync playlist videos")
    parser.add_argument("--export", help="Export playlist structure to JSON")
    parser.add_argument("--create-series", nargs=2, metavar=("NAME", "TUTORIAL_IDS"), help="Create series playlist")
    parser.add_argument("--reorder", nargs=2, metavar=("PLAYLIST_ID", "ORDER"), help="Reorder playlist")
    parser.add_argument("--create-guide", help="Create strategy guide")
    args = parser.parse_args()
    
    if args.create_guide:
        create_playlist_strategy_guide(args.create_guide)
        return
    
    manager = PlaylistManager()
    
    if args.create_all:
        results = manager.create_all_playlists()
        print(f"\nCreated {len([r for r in results.values() if r])} playlists")
    
    if args.sync:
        for pl_id, pl_config in manager.playlists.items():
            yt_id = manager._find_playlist_by_title(pl_config.title)
            if yt_id:
                manager._sync_playlist_videos(yt_id, pl_config)
                print(f"Synced: {pl_config.title}")
    
    if args.export:
        manager.export_playlist_structure(args.export)
    
    if args.create_series:
        name, ids = args.create_series
        tutorial_ids = ids.split(",")
        pl_id = manager.create_series_playlist(name, tutorial_ids)
        print(f"Created series playlist: {pl_id}")
    
    if args.reorder:
        pl_id, order = args.reorder
        if manager.reorder_playlist(pl_id, order):
            print(f"Reordered {pl_id} by {order}")

if __name__ == "__main__":
    main()